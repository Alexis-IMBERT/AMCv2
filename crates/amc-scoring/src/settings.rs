use amc_project::{Options, Subject};

use crate::{Error, Result, value::format_number};

/// Direction in which marks are rounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    Down,
    Nearest,
    Up,
}

/// How marks are computed. The default values are those of AMC.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Darkness from which a box is ticked, from 0 to 1.
    pub threshold: f64,
    /// Darkness above which a box is considered erased.
    pub threshold_up: f64,
    /// Mark for a total of 0.
    pub null: f64,
    /// Lowest mark.
    pub floor: Option<f64>,
    /// Mark for a perfect sheet. The mark is the total if it is 0.
    pub maximum: f64,
    /// Whether marks above `maximum` are lowered.
    pub ceiling: bool,
    /// Marks are multiples of this value. No rounding if it is not positive.
    pub grain: f64,
    pub rounding: Option<Rounding>,
    /// Sheet filled by the teacher with the correct answers.
    pub postcorrect_student: Option<i64>,
    pub postcorrect_copy: i64,
    /// Whether that sheet also tells which questions are multiple.
    pub postcorrect_set_multiple: bool,
    /// Only reads the codes of sheets shared by several students.
    pub multiple_codes_only: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            threshold: 0.15,
            threshold_up: 1.0,
            null: 0.0,
            floor: None,
            maximum: 20.0,
            ceiling: true,
            grain: 0.5,
            rounding: Some(Rounding::Down),
            postcorrect_student: None,
            postcorrect_copy: 0,
            postcorrect_set_multiple: false,
            multiple_codes_only: false,
        }
    }
}

impl Settings {
    pub fn from_options(options: &Options) -> Result<Self> {
        let default = Self::default();
        let text = |name| options.text(name).map(str::trim).filter(|t| !t.is_empty());
        let number = |name: &'static str, default: f64| match text(name) {
            Some(value) => parse(name, value),
            None if options.text(name).is_none() => Ok(default),
            // AMC would consider all boxes as ticked.
            None if name.starts_with("seuil") => Err(invalid(name, "")),
            None => Ok(0.0),
        };
        // Same truth as in Perl.
        let boolean = |name, default| {
            options
                .text(name)
                .map_or(default, |value| !matches!(value, "" | "0"))
        };
        let integer = |name: &'static str| {
            text(name).map_or(Ok(0), |value| {
                value.parse::<i64>().map_err(|_| invalid(name, value))
            })
        };
        Ok(Self {
            threshold: number("seuil", default.threshold)?,
            threshold_up: number("seuil_up", default.threshold_up)?,
            null: number("note_null", default.null)?,
            // AMC ignores words here.
            floor: text("note_min")
                .filter(|value| !value.contains(|c: char| c.is_ascii_alphabetic()))
                .map(|value| parse("note_min", value))
                .transpose()?,
            maximum: number("note_max", default.maximum)?,
            ceiling: boolean("note_max_plafond", default.ceiling),
            grain: number("note_grain", default.grain)?,
            rounding: match options.text("note_arrondi") {
                None => default.rounding,
                Some(scheme) => Rounding::parse(scheme),
            },
            postcorrect_student: Some(integer("postcorrect_student")?).filter(|s| *s != 0),
            postcorrect_copy: integer("postcorrect_copy")?,
            postcorrect_set_multiple: boolean("postcorrect_set_multiple", false),
            multiple_codes_only: false,
        })
    }

    /// The same settings for a subject. The sheet of the teacher is one of the
    /// current subject: a subject that was kept has its own.
    pub(crate) fn for_subject(&self, subject: &Subject) -> Result<Self> {
        let Subject::Kept(version) = subject else {
            return Ok(self.clone());
        };
        let own = Self::from_options(version.project.options())?;
        Ok(Self {
            postcorrect_student: own.postcorrect_student,
            postcorrect_copy: own.postcorrect_copy,
            postcorrect_set_multiple: own.postcorrect_set_multiple,
            ..self.clone()
        })
    }

    /// Values stored with the marks, under the names used by AMC.
    pub(crate) fn variables(&self) -> Vec<(&'static str, String)> {
        let rounded = self.grain > 0.0;
        let flag = |value: bool| u8::from(value).to_string();
        let postcorrect = self.postcorrect_student.is_some();
        let sheet = |number: i64| {
            if postcorrect {
                number.to_string()
            } else {
                String::new()
            }
        };
        vec![
            ("darkness_threshold", format_number(self.threshold)),
            ("darkness_threshold_up", format_number(self.threshold_up)),
            ("mark_null", format_number(self.null)),
            (
                "mark_floor",
                self.floor.map(format_number).unwrap_or_default(),
            ),
            ("mark_max", format_number(self.maximum)),
            ("ceiling", flag(self.ceiling)),
            (
                "rounding",
                self.rounding
                    .filter(|_| rounded)
                    .map_or("", Rounding::name)
                    .into(),
            ),
            (
                "granularity",
                format_number(if rounded { self.grain } else { 1.0 }),
            ),
            (
                "postcorrect_student",
                sheet(self.postcorrect_student.unwrap_or_default()),
            ),
            ("postcorrect_copy", sheet(self.postcorrect_copy)),
            (
                "postcorrect_set_multiple",
                flag(self.postcorrect_set_multiple),
            ),
        ]
    }

    /// Mark from the total of the scores and the highest possible total.
    pub(crate) fn mark(&self, total: f64, highest: f64) -> f64 {
        if highest <= 0.0 {
            return total;
        }
        let (grain, rounding) = if self.grain > 0.0 {
            (self.grain, self.rounding)
        } else {
            (1.0, None)
        };
        let span = self.maximum - self.null;
        // The order of the operations matters for the rounding.
        let steps = if self.maximum > 0.0 {
            span / grain * total / highest
        } else {
            total / grain
        };
        let steps = match rounding {
            None => steps,
            Some(Rounding::Down) => steps.floor(),
            Some(Rounding::Nearest) => (steps + 0.5).floor(),
            Some(Rounding::Up) => steps.ceil(),
        };
        let mut mark = steps * grain + self.null;
        if self.maximum > 0.0 && self.ceiling && (mark - self.maximum) * span > 0.0 {
            mark = self.maximum;
        }
        // The mark of a perfect sheet can be lower than that of an empty one.
        if let Some(floor) = self.floor
            && ((self.maximum == 0.0 && mark < floor) || (mark - floor) * span < 0.0)
        {
            mark = floor;
        }
        mark
    }
}

impl Rounding {
    /// AMC only looks at the first letter of `inf`, `normal` or `sup`.
    fn parse(scheme: &str) -> Option<Self> {
        match scheme.chars().next()?.to_ascii_lowercase() {
            'i' => Some(Self::Down),
            'n' => Some(Self::Nearest),
            's' => Some(Self::Up),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Down => "inf",
            Self::Nearest => "normal",
            Self::Up => "sup",
        }
    }
}

fn parse(name: &'static str, value: &str) -> Result<f64> {
    value
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|number: &f64| number.is_finite())
        .ok_or_else(|| invalid(name, value))
}

fn invalid(name: &'static str, value: &str) -> Error {
    Error::InvalidOption {
        name,
        value: value.into(),
    }
}
