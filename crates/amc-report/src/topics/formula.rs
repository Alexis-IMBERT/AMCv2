//! Formulas of the spreadsheets for the topics. Contrary to those of AMC, they
//! give the same rounded values as the other files.

use amc_scoring::Value;

use super::{Aggregate, Key, Level, Outcome, Scale, Source, Topic, results::Part};
use crate::spreadsheet::{digits, reference, row_ranges};

impl Topic {
    /// Formula of a value, from the columns of what it is made of. `None` if
    /// the spreadsheet cannot compute it, or would round it another way.
    pub fn formula(
        &self,
        outcome: &Outcome,
        row: usize,
        column: impl Fn(Source) -> Option<(usize, bool)>,
    ) -> Option<String> {
        let score = self.score_formula(outcome, row, column)?;
        let mut number = match self.key {
            Key::Score => outcome.score,
            Key::Ratio => outcome.score / outcome.maximum,
        };
        let mut formula = if self.key == Key::Score || outcome.maximum == 1.0 {
            score
        } else {
            format!("{score}/{}", outcome.maximum)
        };
        // The cells contain 0.5 for 50 %.
        let unit = if self.is_percentage() { 100.0 } else { 1.0 };
        let mut rounding = (None, self.value_decimals());
        match self.scale {
            Scale::Percentage => rounding.1 += 2,
            Scale::Linear {
                factor,
                offset,
                step,
            } => {
                if factor != 1.0 {
                    formula = format!("{factor}*{formula}");
                }
                if offset != 0.0 {
                    formula = format!("{offset}+{formula}");
                }
                number = number * factor + offset;
                rounding.0 = step.map(|(step, _)| step);
            }
        }
        if let Some(ceiling) = self.ceiling {
            formula = format!("MIN({};{formula})", ceiling / unit);
            number = number.min(ceiling / unit);
        }
        if let Some(floor) = self.floor {
            formula = format!("MAX({};{formula})", floor / unit);
            number = number.max(floor / unit);
        }
        let result = match rounding {
            (Some(step), _) => {
                formula = format!("{step}*ROUND(({formula})/{step};0)");
                step * digits(number / step).round()
            }
            (None, decimals) => {
                formula = format!("ROUND({formula};{decimals})");
                let power = 10_f64.powi(decimals as i32);
                digits(number * power).round() / power
            }
        };
        ((result * unit - outcome.value).abs() < 1e-9).then_some(formula)
    }

    fn score_formula(
        &self,
        outcome: &Outcome,
        row: usize,
        column: impl Fn(Source) -> Option<(usize, bool)>,
    ) -> Option<String> {
        let mut parts = Vec::new();
        for part in &outcome.parts {
            let (column, is_percentage) = column(part.source)?;
            parts.push((column, is_percentage, part));
        }
        parts.sort_by_key(|(column, ..)| *column);
        let mut plain: Vec<_> = parts.iter().filter(|p| !p.1).map(|p| p.0).collect();
        plain.dedup();
        if plain.len() + parts.iter().filter(|p| p.1).count() != parts.len() {
            return None;
        }
        let cell = |(column, is_percentage, _): &(usize, bool, &Part)| {
            let cell = reference(row, *column);
            if *is_percentage {
                format!("100*{cell}")
            } else {
                cell
            }
        };
        let percentages = parts.iter().filter(|part| part.1).map(cell);
        let ranges = row_ranges(row, &plain);
        let ranges = ranges.split(';').filter(|range| !range.is_empty());
        let ranges: Vec<_> = ranges.map(str::to_owned).chain(percentages).collect();
        let ratios = parts.iter().map(|part| match part.2.maximum {
            1.0 => cell(part),
            maximum => format!("{}/{maximum}", cell(part)),
        });
        let ratios: Vec<_> = ratios.collect();
        Some(match &self.aggregate {
            Aggregate::SumScores => format!("SUM({})", ranges.join(";")),
            Aggregate::SumRatios => sum(&ratios),
            Aggregate::MaxScore => format!("MAX({})", ranges.join(";")),
            Aggregate::MinScore => format!("MIN({})", ranges.join(";")),
            Aggregate::MaxRatio => format!("MAX({})", ratios.join(";")),
            Aggregate::MinRatio => format!("MIN({})", ratios.join(";")),
            Aggregate::Count(low, high) => {
                let counts = ranges.iter().map(|range| {
                    if low == high {
                        format!("SUMPRODUCT(({range}={low})*1)")
                    } else {
                        format!("SUMPRODUCT(({range}>={low})*({range}<={high}))")
                    }
                });
                sum(&counts.collect::<Vec<_>>())
            }
            // The spreadsheet does not contain the reasons.
            Aggregate::CountReasons(..) => return None,
        })
    }

    /// Condition for a value to be between the limits of a level.
    pub fn level_condition(&self, level: &Level, value: &str) -> String {
        let unit = if self.is_percentage() { 100.0 } else { 1.0 };
        let minimum = level
            .minimum
            .map(|limit| format!("{value}>={}", limit / unit));
        let maximum = level
            .maximum
            .map(|limit| format!("{value}<{}", limit / unit));
        match (minimum, maximum) {
            (Some(minimum), Some(maximum)) => format!("AND({minimum};{maximum})"),
            (Some(one), None) | (None, Some(one)) => one,
            (None, None) => "TRUE()".into(),
        }
    }

    /// Formula for the code of the level of a value.
    pub fn level_formula(&self, value: &str) -> String {
        let mut formula = String::new();
        for level in &self.levels {
            let condition = self.level_condition(level, value);
            formula += &format!("IF({condition};{};", level.formula_code());
        }
        format!("{formula}\"?\"{}", ")".repeat(self.levels.len()))
    }
}

fn sum(terms: &[String]) -> String {
    match terms {
        [one] => one.clone(),
        _ => format!("({})", terms.join("+")),
    }
}

impl Level {
    /// The code in a formula.
    pub fn formula_code(&self) -> String {
        match self.code_number() {
            Some(number) => number.to_string(),
            None => format!("\"{}\"", self.code.to_string().replace('"', "\"\"")),
        }
    }

    pub fn code_number(&self) -> Option<f64> {
        let text = self.code.to_string();
        // `01` and `1e3` are not numbers for the students.
        let number = Value::is_numeric_text(&text).then(|| self.code.number());
        number.filter(|number| number.to_string() == text)
    }
}
