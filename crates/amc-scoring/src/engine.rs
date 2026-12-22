//! Score of a question, like `AMC::Scoring`.

use crate::{
    Unsupported,
    directives::{self, Directive},
    environment::{Answers, Environment},
    value::Value,
};

type Result<T> = std::result::Result<T, Unsupported>;

/// Scoring strategy used when nothing else is given.
const DEFAULT_STRATEGY: &str = "e=0,b=1,m=0,v=0,d=0,auto=-1,";

#[derive(Debug, Clone, Default)]
pub(crate) struct Question {
    pub id: i64,
    pub title: String,
    pub multiple: bool,
    pub simple: bool,
    pub indicative: bool,
    /// Strategy for all questions of this type.
    pub default_strategy: String,
    pub strategy: String,
    pub answers: Vec<Answer>,
    /// Score given by an external program.
    pub external: Option<Value>,
}

#[derive(Debug, Clone)]
pub(crate) struct Answer {
    /// 0 is "none of the above".
    pub id: i64,
    pub correct: i64,
    /// `None` if the box was not captured, -1 if the capture is not usable.
    pub ticked: Option<i64>,
    pub strategy: String,
}

/// Reason of a score, stored with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    Normal,
    External,
    Empty,
    Error,
    Forced,
    /// The score was brought to the lowest or highest score.
    Bounded,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::External => "X",
            Self::Empty => "V",
            Self::Error => "E",
            Self::Forced => "F",
            Self::Bounded => "P",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Score {
    pub score: Value,
    pub maximum: Value,
    pub reason: Reason,
    /// Formulas that are wrong for AMC too.
    pub warnings: Vec<String>,
}

/// Scoring of one sheet.
pub(crate) struct Engine {
    default: Environment,
    /// Main strategy only, for the directives about the whole sheet.
    sheet: Environment,
}

impl Engine {
    pub fn new(main_strategy: &str) -> Self {
        Self {
            default: Environment::new(&format!("{DEFAULT_STRATEGY}{main_strategy}")),
            sheet: Environment::new(main_strategy),
        }
    }

    /// Scores the answers of the student, then those of a perfect sheet.
    ///
    /// Without captured sheet, `as_perfect` scores perfect answers instead of
    /// those of the student.
    pub fn score(&self, question: &Question, as_perfect: bool) -> Result<Score> {
        let mut environment = self.default.for_question();
        environment.add_directives(&question.default_strategy);
        environment.add_directives(&question.strategy);
        let mut scorer = Scorer {
            question,
            environment,
        };
        scorer.environment.set_answers(Answers::Student);
        let (score, reason) = scorer.score(as_perfect, true)?;
        scorer.environment.set_answers(Answers::Perfect);
        let maximum = scorer.maximum()?;
        let warnings = scorer.environment.take_warnings();
        if question.indicative && !scorer.environment.has_directive("MAX") {
            // Gives global variables the values from the student's answers.
            scorer.score(false, true)?;
            scorer.environment.take_warnings();
        }
        Ok(Score {
            score,
            maximum,
            reason,
            warnings,
        })
    }

    /// Directive about the whole sheet, `None` if it does not exist.
    pub fn sheet_directive(&mut self, key: &str) -> Result<Option<Value>> {
        if self.sheet.has_directive(key) {
            self.sheet.directive(key).map(Some)
        } else {
            Ok(None)
        }
    }
}

struct Scorer<'a> {
    question: &'a Question,
    environment: Environment,
}

impl Scorer<'_> {
    fn maximum(&mut self) -> Result<Value> {
        if self.environment.has_directive("MAX") {
            return self.environment.directive("MAX");
        }
        let with_global = !self.question.indicative;
        self.score(true, with_global).map(|(score, _)| score)
    }

    /// `perfect` scores the correct answers instead of the ticked ones.
    fn score(&mut self, perfect: bool, with_global: bool) -> Result<(Value, Reason)> {
        self.environment.clear_errors();
        if let Some(score) = &self.question.external {
            return Ok((score.clone(), Reason::External));
        }

        let question = self.question;
        let ticked = |answer: &Answer| {
            if perfect {
                answer.correct
            } else {
                answer.ticked.unwrap_or(0)
            }
        };
        self.count(ticked);
        for answer in question.answers.iter().filter(|a| ticked(a) != 0) {
            self.environment
                .set_variables_from(&answer.strategy, with_global)?;
        }
        self.environment.set_variables(with_global)?;

        if self.environment.has_errors() {
            return Ok((self.environment.directive("e")?, Reason::Error));
        }
        if self.environment.variable("N_TICKED").number() == 0.0 {
            return Ok((self.environment.directive("v")?, Reason::Empty));
        }
        if (!perfect && self.is_inconsistent()) || self.environment.variable("INVALID").is_true() {
            return Ok((self.environment.directive("e")?, Reason::Error));
        }
        // `IMULT` cannot be changed by the strategy, except with `setx`.
        if self.environment.variable("IMULT").is_true() {
            self.multiple(perfect)
        } else {
            let last_ticked = question.answers.iter().rfind(|a| ticked(a) != 0);
            Ok((self.simple(last_ticked)?, Reason::Normal))
        }
    }

    /// Sets the variables that count answers.
    fn count(&mut self, ticked: impl Fn(&Answer) -> i64) {
        let answers = &self.question.answers;
        let count = |filter: &dyn Fn(&Answer) -> bool| {
            Value::from(answers.iter().filter(|a| filter(a)).count() as f64)
        };
        let plain = |a: &Answer| a.id != 0;
        let correct = |a: &Answer| a.id != 0 && a.correct != 0;
        let wrong = |a: &Answer| a.id != 0 && a.correct == 0;
        let none_ticked = answers.iter().rfind(|a| a.id == 0).map_or_else(
            || Value::Text(String::new()),
            |a| a.ticked.map_or(Value::Undef, |t| Value::from(t as f64)),
        );
        let is = |value: bool| Value::from(f64::from(u8::from(value)));
        let variables = [
            ("NB", count(&correct)),
            ("NM", count(&wrong)),
            ("NBC", count(&|a| correct(a) && ticked(a) != 0)),
            ("NMC", count(&|a| wrong(a) && ticked(a) != 0)),
            ("N", count(&plain)),
            ("N_ALL", count(&|_| true)),
            ("N_RIGHT", count(&|a| a.correct == ticked(a))),
            (
                "N_TICKED",
                Value::from(answers.iter().map(&ticked).sum::<i64>() as f64),
            ),
            ("NONEOF_TICKED", none_ticked),
            ("IMULT", is(self.question.multiple)),
            ("IS", is(self.question.simple)),
        ];
        for (name, value) in variables {
            self.environment.set(name, value);
        }
    }

    /// More than one answer to a simple question, or "none of the above" with
    /// another answer.
    fn is_inconsistent(&self) -> bool {
        let ticked = self.environment.variable("N_TICKED").number();
        if self.environment.variable("IMULT").is_true() {
            ticked != 1.0 && self.environment.variable("NONEOF_TICKED").is_true()
        } else {
            ticked > 1.0
        }
    }

    /// Value of the `formula` directive, if it is not blank.
    fn formula_score(&mut self) -> Result<Option<Value>> {
        match self.environment.formula("formula") {
            Some(formula) if !formula.trim().is_empty() => {
                self.environment.directive("formula").map(Some)
            }
            _ => Ok(None),
        }
    }

    fn multiple(&mut self, perfect: bool) -> Result<(Value, Reason)> {
        self.expand_multiple()?;
        let score = match self.formula_score()? {
            Some(score) => score,
            None => self.sum_of_answers(perfect)?,
        };
        self.adjust(score)
    }

    /// Rewrites `haut` and `mz` with the other directives.
    fn expand_multiple(&mut self) -> Result<()> {
        let environment = &mut self.environment;
        let high = environment.directive("haut")?;
        if high.is_true() {
            environment.set_directive("d", &Value::Text(format!("{high}-N")));
            if !environment.has_directive("p") {
                environment.set_directive("p", &0.0.into());
            }
            return Ok(());
        }
        let all_or_nothing = environment.directive("mz")?;
        if all_or_nothing.is_true() {
            environment.set_directive("d", &all_or_nothing);
            if !environment.has_directive("p") {
                environment.set_directive("p", &0.0.into());
            }
            environment.set_directive("b", &0.0.into());
            let floor = environment.directive("p")?.number();
            let penalty = -(all_or_nothing.number().abs() + floor.abs() + 1.0);
            environment.set_directive("m", &penalty.into());
        }
        Ok(())
    }

    fn sum_of_answers(&mut self, perfect: bool) -> Result<Value> {
        let mut score = 0.0;
        for answer in self.question.answers.iter().filter(|a| a.id != 0) {
            let right = perfect || answer.ticked.unwrap_or(0) == answer.correct;
            let (code, force) = if right {
                ("b", "bforce")
            } else {
                ("m", "mforce")
            };
            let mut environment = self.environment.for_answer();
            environment.add_directives(&answer.strategy);
            score += environment.directive(code)?.number();
            if environment.has_directive(force) {
                let forced = environment.directive(force)?;
                self.environment.set_directive("force", &forced);
            }
        }
        Ok(score.into())
    }

    /// Applies a forced score, or the shift and the bounds.
    fn adjust(&mut self, mut score: Value) -> Result<(Value, Reason)> {
        let environment = &mut self.environment;
        if environment.has_directive("force") {
            return Ok((environment.directive("force")?, Reason::Forced));
        }
        let mut reason = Reason::Normal;
        let shift = environment.directive("d")?;
        if shift.is_defined() {
            score = (score.number() + shift.number()).into();
        }
        let floor = environment.directive("p")?;
        if floor.is_defined() && score.number() < floor.number() {
            score = floor;
            reason = Reason::Bounded;
        }
        let ceiling = environment.directive("P")?;
        if ceiling.is_defined() && score.number() > ceiling.number() {
            score = ceiling;
            reason = Reason::Bounded;
        }
        Ok((score, reason))
    }

    fn simple(&mut self, ticked: Option<&Answer>) -> Result<Value> {
        let environment = &mut self.environment;
        if environment.has_directive("mz") {
            let score = environment.directive("mz")?;
            environment.set_directive("b", &score);
            environment.set_directive("d", &0.0.into());
        }
        if let Some(score) = self.formula_score()? {
            return Ok(score);
        }
        let (id, strategy) = ticked.map_or((0, ""), |a| (a.id, &a.strategy));
        let plain = directives::parse(strategy).into_iter().rev();
        let mut plain = plain.filter_map(|directive| match directive {
            Directive::Plain(value) => Some(value),
            Directive::Named(..) => None,
        });
        let environment = &mut self.environment;
        if let Some(value) = plain.next() {
            return environment.evaluate(Some(&value));
        }
        let auto = environment.directive("auto")?.number();
        if auto > -1.0 {
            return Ok((id as f64 + auto - 1.0).into());
        }
        let right = environment.variable("N_RIGHT").number();
        let all = environment.variable("N_ALL").number();
        environment.directive(if right == all { "b" } else { "m" })
    }
}
