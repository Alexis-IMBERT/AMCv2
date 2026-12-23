//! Mistakes in the questions, that LaTeX does not see.

use std::{collections::HashMap, path::Path};

use serde::Serialize;

use crate::{
    Result,
    files::{self, Message},
};

/// Mistake of the author of the subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mistake {
    #[error(
        "sheet {sheet}, question {question}: {correct} of the {total} answers are correct, but a simple question needs exactly one"
    )]
    WrongNumberOfCorrectAnswers {
        sheet: i64,
        question: String,
        correct: usize,
        total: usize,
    },
    #[error("sheet {sheet}: question {question} is used several times")]
    RepeatedQuestion { sheet: i64, question: String },
    #[error("sheet {sheet}: an answer is outside a question, after question {question}")]
    AnswerOutsideQuestion { sheet: i64, question: String },
    #[error("sheet {sheet}, question {question}: answer number {answer} is used several times")]
    RepeatedAnswer {
        sheet: i64,
        question: String,
        answer: i64,
    },
}

#[derive(Default)]
struct Question {
    answers: HashMap<i64, bool>,
    multiple: bool,
    indicative: bool,
    /// The other answers are given later.
    partial: bool,
    closed: bool,
}

#[derive(Default)]
struct Sheet {
    number: i64,
    questions: Vec<Question>,
    /// Position in `questions` for each number.
    known: HashMap<i64, usize>,
    /// Position of the current question.
    current: Option<usize>,
    name: String,
    /// Its questions were already checked on another sheet.
    same_as_another: bool,
}

impl Sheet {
    fn current(&mut self) -> &mut Question {
        let position = *self.current.get_or_insert_with(|| {
            self.questions.push(Question::default());
            self.questions.len() - 1
        });
        &mut self.questions[position]
    }

    /// Checks the current question, once all its answers are known.
    fn check(&self, corrected_later: bool) -> Option<Mistake> {
        let question = &self.questions[self.current?];
        let correct = question.answers.values().filter(|c| **c).count();
        let any_number = corrected_later
            || self.same_as_another
            || question.multiple
            || question.partial
            || question.indicative;
        (!any_number && correct != 1).then(|| Mistake::WrongNumberOfCorrectAnswers {
            sheet: self.number,
            question: self.name.clone(),
            correct,
            total: question.answers.len(),
        })
    }
}

/// Finds the mistakes of the subject, from the `.amc` file written with it.
pub fn check(path: &Path) -> Result<Vec<Mistake>> {
    Ok(find_mistakes(&files::messages(&files::read(path)?)?))
}

pub(crate) fn find_mistakes(messages: &[Message]) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    let mut names: HashMap<i64, &str> = HashMap::new();
    let mut sheet = Sheet::default();
    // The correct answers may be those of a sheet filled in by the teacher.
    let mut corrected_later = false;
    for message in messages {
        match message {
            Message::Question(number) => {
                mistakes.extend(sheet.check(corrected_later));
                let name = names.get(number).copied().unwrap_or("unknown");
                let known = sheet.known.get(number).copied();
                match known.map(|position| &mut sheet.questions[position]) {
                    Some(question) if question.partial => {
                        question.partial = false;
                        question.closed = false;
                        sheet.current = known;
                    }
                    question => {
                        if question.is_some() {
                            mistakes.push(Mistake::RepeatedQuestion {
                                sheet: sheet.number,
                                question: name.into(),
                            });
                        }
                        sheet.current = None;
                        sheet.current();
                        sheet.known.extend(sheet.current.map(|p| (*number, p)));
                    }
                }
                sheet.name = name.into();
            }
            Message::Partial => sheet.current().partial = true,
            Message::EndOfQuestion => sheet.current().closed = true,
            Message::Sheet(number) => {
                mistakes.extend(sheet.check(corrected_later));
                sheet = Sheet {
                    number: *number,
                    ..Sheet::default()
                };
            }
            Message::SameAs(_) => sheet.same_as_another = true,
            Message::Name(number, name) => {
                names.insert(*number, name);
            }
            Message::Multiple => sheet.current().multiple = true,
            Message::Indicative => sheet.current().indicative = true,
            Message::Answer(answer, correct) => {
                let question = sheet.current();
                let outside = question.closed;
                let repeated = question.answers.insert(*answer, *correct).is_some();
                if outside {
                    mistakes.push(Mistake::AnswerOutsideQuestion {
                        sheet: sheet.number,
                        question: sheet.name.clone(),
                    });
                }
                if repeated {
                    mistakes.push(Mistake::RepeatedAnswer {
                        sheet: sheet.number,
                        question: sheet.name.clone(),
                        answer: *answer,
                    });
                }
            }
            Message::Variable(name, value) if name == "postcorrect" => {
                corrected_later = value != "0";
            }
            _ => {}
        }
    }
    mistakes.extend(sheet.check(corrected_later));
    mistakes
}
