//! Computations, of the packages fp and pgfmath and of the numbers that AMC reads:
//! from LaTeX to Typst.

/// A computation, as Typst code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    pub code: String,
    /// How many random numbers it draws.
    pub draws: usize,
    /// How strongly its parts are bound: a sum is 1, a product 2, the rest 3.
    strength: u8,
}

/// Functions that have the same meaning in Typst.
const FUNCTIONS: &[&str] = &[
    "sqrt", "exp", "sin", "cos", "tan", "abs", "min", "max", "ln", "floor", "ceil", "sinh", "cosh",
    "tanh", "fact",
];

/// Reads a computation. `variables` are the macros that the source has computed, and
/// `first` is the number of its first random number.
pub fn convert(source: &str, variables: &[String], first: usize) -> Option<Expression> {
    let source = source
        .replace("\\times", "*")
        .replace("\\cdot", "*")
        .replace(['{', '}'], " ");
    let mut parser = Parser {
        text: source.chars().filter(|c| !c.is_whitespace()).collect(),
        at: 0,
        variables,
        first,
        draws: 0,
    };
    let (code, strength) = parser.sum()?;
    (parser.at == parser.text.len()).then_some(Expression {
        code,
        strength,
        draws: parser.draws,
    })
}

struct Parser<'a> {
    text: Vec<char>,
    at: usize,
    variables: &'a [String],
    first: usize,
    draws: usize,
}

type Part = (String, u8);

fn bound((code, strength): Part, least: u8) -> String {
    if strength < least {
        format!("({code})")
    } else {
        code
    }
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn take(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        self.at += usize::from(found);
        found
    }

    fn sum(&mut self) -> Option<Part> {
        let mut left = self.product()?;
        loop {
            let sign = match self.peek() {
                Some(c @ ('+' | '-')) => c,
                _ => return Some(left),
            };
            self.at += 1;
            let right = self.product()?;
            left = (format!("{} {sign} {}", bound(left, 1), bound(right, 2)), 1);
        }
    }

    fn product(&mut self) -> Option<Part> {
        let mut left = self.signed()?;
        loop {
            let sign = match self.peek() {
                Some(c @ ('*' | '/' | ':')) => {
                    if c == ':' {
                        '/'
                    } else {
                        c
                    }
                }
                _ => return Some(left),
            };
            self.at += 1;
            let right = self.signed()?;
            left = (format!("{} {sign} {}", bound(left, 2), bound(right, 3)), 2);
        }
    }

    fn signed(&mut self) -> Option<Part> {
        if self.take('-') {
            let part = self.signed()?;
            return Some((format!("-{}", bound(part, 3)), 2));
        }
        self.take('+');
        self.power()
    }

    fn power(&mut self) -> Option<Part> {
        let base = self.atom()?;
        let starts = self.at;
        if self.take('^') || (self.take('*') && self.take('*')) {
            let power = self.signed()?;
            return Some((format!("calc.pow({}, {})", base.0, power.0), 3));
        }
        self.at = starts;
        Some(base)
    }

    fn arguments(&mut self) -> Option<Vec<String>> {
        let mut arguments = vec![];
        if !self.take('(') {
            return None;
        }
        if self.take(')') {
            return Some(arguments);
        }
        loop {
            arguments.push(self.sum()?.0);
            if self.take(')') {
                return Some(arguments);
            }
            if !self.take(',') && !self.take(':') {
                return None;
            }
        }
    }

    fn word(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        self.text[start..self.at].iter().collect()
    }

    fn atom(&mut self) -> Option<Part> {
        match self.peek()? {
            '(' => {
                self.at += 1;
                let inside = self.sum()?;
                self.take(')').then_some(inside)
            }
            '\\' => {
                self.at += 1;
                let name = self.word();
                if name == "pi" {
                    return Some(("calc.pi".into(), 3));
                }
                self.variables.contains(&name).then_some((name, 3))
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = self.at;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    self.at += 1;
                }
                let is_power = self.peek().is_some_and(|c| c == 'e' || c == 'E')
                    && self
                        .text
                        .get(self.at + 1)
                        .is_some_and(|c| c.is_ascii_digit() || *c == '-' || *c == '+');
                if is_power {
                    self.at += 2;
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        self.at += 1;
                    }
                }
                let number: String = self.text[start..self.at].iter().collect();
                let number = if number.starts_with('.') {
                    format!("0{number}")
                } else {
                    number
                };
                number.parse::<f64>().ok()?;
                Some((number, 3))
            }
            c if c.is_ascii_alphabetic() => {
                let name = self.word();
                let code = match name.as_str() {
                    // The package fp also takes names without their backslash.
                    _ if self.variables.contains(&name) => name,
                    "pi" => "calc.pi".into(),
                    "random" | "rand" | "rnd" => {
                        let mut arguments = vec![(self.first + self.draws).to_string()];
                        self.draws += 1;
                        if self.peek() == Some('(') {
                            arguments.extend(self.arguments()?);
                        }
                        // One bound is the last one.
                        if arguments.len() == 2 {
                            arguments.insert(1, "1".into());
                        }
                        let code = format!("random({})", arguments.join(", "));
                        if name == "rand" {
                            format!("(2 * {code} - 1)")
                        } else {
                            code
                        }
                    }
                    "trunc" | "round" | "clip" => {
                        let mut arguments = self.arguments()?;
                        if arguments.len() == 1 {
                            arguments.push(if name == "clip" {
                                return Some((arguments.remove(0), 1));
                            } else {
                                "0".into()
                            });
                        }
                        let name = if name == "trunc" {
                            "truncated"
                        } else {
                            "rounded"
                        };
                        format!("{name}({})", arguments.join(", "))
                    }
                    "int" => format!("truncated({}, 0)", self.arguments()?.join(", ")),
                    "root" => {
                        let arguments = self.arguments()?;
                        let [index, number] = arguments.as_slice() else {
                            return None;
                        };
                        format!("calc.root({number}, {index})")
                    }
                    "neg" => {
                        let arguments = self.arguments()?;
                        let [number] = arguments.as_slice() else {
                            return None;
                        };
                        return Some((format!("-({number})"), 1));
                    }
                    "pow" => {
                        let arguments = self.arguments()?;
                        let [power, base] = arguments.as_slice() else {
                            return None;
                        };
                        format!("calc.pow({base}, {power})")
                    }
                    "mod" => format!("calc.rem({})", self.arguments()?.join(", ")),
                    "factorial" => format!("calc.fact({})", self.arguments()?.join(", ")),
                    "arcsin" | "asin" | "arccos" | "acos" | "arctan" | "atan" => {
                        let name = name.trim_start_matches("arc").trim_start_matches('a');
                        format!("calc.a{name}({}).rad()", self.arguments()?.join(", "))
                    }
                    _ if FUNCTIONS.contains(&name.as_str()) => {
                        format!("calc.{name}({})", self.arguments()?.join(", "))
                    }
                    _ => return None,
                };
                Some((code, 3))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computations() {
        let variables = ["VQa".to_owned()];
        for (latex, typst) in [
            ("trunc(2 + random * 4,0)", "truncated(2 + random(1) * 4, 0)"),
            ("\\VQa*(1+2)", "VQa * (1 + 2)"),
            ("pi*1.5^2", "calc.pi * calc.pow(1.5, 2)"),
            ("-5/7", "-5 / 7"),
            ("9.97e25", "9.97e25"),
            ("sqrt(0.00123)", "calc.sqrt(0.00123)"),
            ("round(neg(ln(2)),3)", "rounded(-(calc.ln(2)), 3)"),
            ("1-(2-3)", "1 - (2 - 3)"),
        ] {
            assert_eq!(convert(latex, &variables, 1).unwrap().code, typst);
        }
        assert_eq!(convert("\\other+1", &variables, 1), None);
        assert_eq!(
            convert("random-random(9)", &variables, 3).unwrap().code,
            "random(3) - random(4, 1, 9)"
        );
    }
}
