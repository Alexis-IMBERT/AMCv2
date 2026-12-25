//! Tree of a formula, and how Perl evaluates it.

use super::{
    Failure::{self, Invalid},
    Result,
    functions::Function,
    operators::{binary, decides, negate, negate_text},
};
use crate::value::Value;

#[derive(Debug)]
pub(super) enum Node {
    Value(Value),
    /// `undef+undef`, which Perl only rejects when it is evaluated.
    UndefOfUndef,
    /// Unknown word. Perl only rejects it where it is not optimized away.
    Bareword(String),
    Unary(&'static str, Box<Node>),
    Binary(&'static str, Box<Node>, Box<Node>),
    /// Chained comparisons.
    Chain(Box<Node>, Vec<(&'static str, Node)>),
    Choice(Box<Node>, Box<Node>, Box<Node>),
    Call(String, Vec<Node>),
    /// Values in parentheses. Where Perl expects only one, it is the last one.
    List(Vec<Node>),
}

impl Node {
    pub fn value(&self) -> Result<Value> {
        match self.fold()?.word() {
            Some(word) => Err(no_value(word)),
            None => self.evaluate(),
        }
    }

    /// Finds the unknown words that Perl would reject.
    ///
    /// Perl computes constants first, and drops the branches they exclude: an
    /// unknown word is accepted in a dropped branch, unless Perl tried to
    /// compute something with it.
    fn fold(&self) -> Result<Folded<'_>> {
        match self {
            Self::Value(Value::Undef) | Self::UndefOfUndef => Ok(Folded::DYNAMIC),
            Self::Value(value) => Ok(Folded::Constant(value.clone())),
            Self::Bareword(word) => Ok(Folded::Bareword(word)),
            Self::Unary(_, node) => self.fold_operation(&[node]),
            Self::Binary(operator @ ("&&" | "||" | "//" | "and" | "or"), left, right) => {
                let (left, right) = (left.fold()?, right.fold()?);
                match left {
                    Folded::Constant(left) if decides(operator, &left) => {
                        Ok(Folded::Constant(left))
                    }
                    Folded::Constant(_) => Ok(right),
                    Folded::Bareword(word) => Err(no_value(word)),
                    Folded::Dynamic { word, first } => Ok(Folded::Dynamic {
                        word: word.or(right.word()),
                        first,
                    }),
                }
            }
            Self::Choice(condition, yes, no) => {
                let (condition, yes, no) = (condition.fold()?, yes.fold()?, no.fold()?);
                match condition {
                    Folded::Constant(value) => Ok(if value.is_true() { yes } else { no }),
                    Folded::Bareword(word) => Err(no_value(word)),
                    Folded::Dynamic { word, first } => Ok(Folded::Dynamic {
                        word: word.or(yes.word()).or(no.word()),
                        first,
                    }),
                }
            }
            Self::Binary(_, left, right) => self.fold_operation(&[left, right]),
            Self::Chain(first, others) => {
                let nodes: Vec<_> = std::iter::once(first.as_ref())
                    .chain(others.iter().map(|(_, node)| node))
                    .collect();
                let operands = Operands::read(&nodes)?;
                Ok(Folded::Dynamic {
                    word: operands.word,
                    // Perl stops at the first comparison of the chain.
                    first: Operands::read(&nodes[..2])?.first,
                })
            }
            Self::List(nodes) if nodes.len() == 1 => nodes[0].fold(),
            Self::List(nodes) => {
                let mut constant = None;
                for node in nodes {
                    constant = match node.fold()? {
                        Folded::Constant(value) => Some(value),
                        _ => None,
                    };
                    if constant.is_none() {
                        break;
                    }
                }
                if let Some(constant) = constant {
                    return Ok(Folded::Constant(constant));
                }
                let operands = Operands::read(&nodes.iter().collect::<Vec<_>>())?;
                Ok(Folded::Dynamic {
                    word: operands.word,
                    first: false,
                })
            }
            Self::Call(name, arguments) => {
                let mut arguments: Vec<_> = arguments.iter().collect();
                if name == "join" && arguments.len() == 2 {
                    // Nothing is between the values: Perl ignores the first argument.
                    arguments.remove(0);
                }
                if Function::find(name).is_some_and(Function::is_builtin) {
                    return self.fold_operation(&arguments);
                }
                let arguments = Operands::read(&arguments)?;
                Ok(Folded::Dynamic {
                    word: arguments.word,
                    first: arguments.first,
                })
            }
        }
    }

    /// Perl computes an operation in advance if all its operands are constants,
    /// and if this gives no warning.
    fn fold_operation<'a>(&'a self, nodes: &[&'a Self]) -> Result<Folded<'a>> {
        // `-word` is a text.
        if let (Self::Unary("-", _), [node]) = (self, nodes)
            && let Folded::Bareword(_) = node.fold()?
        {
            return self.evaluate().map(Folded::Constant);
        }
        let operands = Operands::read(nodes)?;
        match operands.word {
            Some(word) if operands.first => return Err(no_value(word)),
            word if !operands.constant => {
                return Ok(Folded::Dynamic { word, first: false });
            }
            _ => {}
        }
        let warns = operands.texts.iter().any(|text| match self {
            Self::Unary("!", _)
            | Self::Binary("." | "xor" | "eq" | "ne" | "lt" | "gt" | "le" | "ge" | "cmp", ..) => {
                false
            }
            Self::Call(name, _) if Function::find(name).is_some_and(Function::reads_texts) => false,
            Self::Unary(..) => negate_text(text).is_none() && !Value::is_numeric_text(text),
            _ => !Value::is_numeric_text(text),
        });
        if warns {
            return Ok(Folded::DYNAMIC);
        }
        // An error, such as a division by zero, only counts if it is reached.
        Ok(self.evaluate().map_or(Folded::DYNAMIC, Folded::Constant))
    }

    /// Whether this can give several values to a function, or none.
    pub fn is_list(&self) -> bool {
        match self {
            Self::List(nodes) => nodes.len() != 1 || nodes[0].is_list(),
            // `(1) x 3` gives three values, and `1 x 3` only one.
            Self::Binary("x", left, _) => matches!(**left, Self::List(_)),
            Self::Binary("&&" | "||" | "//" | "and" | "or", _, right) => right.is_list(),
            Self::Choice(_, yes, no) => yes.is_list() || no.is_list(),
            _ => false,
        }
    }

    fn evaluate(&self) -> Result<Value> {
        match self {
            Self::Value(value) => Ok(value.clone()),
            Self::UndefOfUndef => Err(Invalid("undef cannot apply to undef".into())),
            // Only reached for `-word`: see `fold`.
            Self::Bareword(word) => Ok(Value::Text(word.clone())),
            Self::Unary("!", node) => Ok((!node.evaluate()?.is_true()).into()),
            Self::Unary(_, node) => Ok(negate(node.evaluate()?)),
            Self::Binary(operator, left, right) => {
                let left = left.evaluate()?;
                if matches!(*operator, "&&" | "||" | "//" | "and" | "or") {
                    return if decides(operator, &left) {
                        Ok(left)
                    } else {
                        right.evaluate()
                    };
                }
                binary(operator, &left, &right.evaluate()?)
            }
            Self::Chain(first, others) => {
                let mut left = first.evaluate()?;
                let mut result = Value::False;
                for (operator, right) in others {
                    let right = right.evaluate()?;
                    result = binary(operator, &left, &right)?;
                    if !result.is_true() {
                        break;
                    }
                    left = right;
                }
                Ok(result)
            }
            Self::Choice(condition, yes, no) => {
                if condition.evaluate()?.is_true() {
                    yes.evaluate()
                } else {
                    no.evaluate()
                }
            }
            Self::List(nodes) => {
                let mut last = Value::Undef;
                for node in nodes {
                    last = node.evaluate()?;
                }
                Ok(last)
            }
            Self::Call(name, arguments) => {
                let arguments = arguments
                    .iter()
                    .map(Self::evaluate)
                    .collect::<Result<Vec<_>>>()?;
                Function::find(name)
                    .ok_or_else(|| Invalid(format!("unknown function {name}")))?
                    .call(name, &arguments)
            }
        }
    }
}

/// What Perl knows about an expression before it evaluates it.
enum Folded<'a> {
    Constant(Value),
    Bareword(&'a str),
    /// Not computed in advance.
    Dynamic {
        /// Unknown word, rejected if this expression is not dropped.
        word: Option<&'a str>,
        /// See [`Operands::first`].
        first: bool,
    },
}

impl<'a> Folded<'a> {
    const DYNAMIC: Self = Self::Dynamic {
        word: None,
        first: false,
    };

    fn word(&self) -> Option<&'a str> {
        match self {
            Self::Constant(_) => None,
            Self::Bareword(word) => Some(word),
            Self::Dynamic { word, .. } => *word,
        }
    }
}

/// What Perl knows about the operands of an operation, or the arguments of a
/// function.
struct Operands<'a> {
    /// Whether all of them are constants or unknown words.
    constant: bool,
    /// Constants that are texts.
    texts: Vec<String>,
    /// Unknown word among them.
    word: Option<&'a str>,
    /// Whether Perl finds this word before anything that is not a constant.
    first: bool,
}

impl<'a> Operands<'a> {
    fn read(nodes: &[&'a Node]) -> Result<Self> {
        let mut operands = Self {
            constant: true,
            texts: Vec::new(),
            word: None,
            first: false,
        };
        // Perl looks from left to right.
        for node in nodes {
            let folded = node.fold()?;
            operands.word = operands.word.or(folded.word());
            match folded {
                Folded::Constant(Value::Text(text)) => operands.texts.push(text),
                Folded::Constant(_) => {}
                Folded::Bareword(_) => operands.first |= operands.constant,
                Folded::Dynamic { first, .. } => {
                    operands.first |= first && operands.constant;
                    operands.constant = false;
                }
            }
        }
        Ok(operands)
    }
}

fn no_value(word: &str) -> Failure {
    Invalid(format!("{word} has no value"))
}
