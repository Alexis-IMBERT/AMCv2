//! Builds the tree of a formula, with the priorities of Perl.

use super::{
    Failure::{Invalid, Unsupported},
    Result,
    functions::Function,
    node::Node,
    tokens::{Token, is_perl_word},
};
use crate::value::Value;

pub(super) fn parse(tokens: &[Token]) -> Result<Node> {
    let mut parser = Parser {
        tokens,
        position: 0,
    };
    let node = parser.low_or()?;
    match parser.peek() {
        None => Ok(node),
        Some(Token::Operator(",")) => Err(Unsupported("list".into())),
        Some(token) => Err(Invalid(format!("syntax error near {token:?}"))),
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn accept(&mut self, operator: &str) -> bool {
        let found = match self.peek() {
            Some(Token::Operator(o)) => *o == operator,
            Some(Token::Name(name)) => name == operator,
            _ => false,
        };
        self.position += usize::from(found);
        found
    }

    fn one_of(&mut self, operators: &[&'static str]) -> Option<&'static str> {
        operators.iter().copied().find(|o| self.accept(o))
    }

    fn peek_operator(&mut self, operators: &[&'static str]) -> Option<&'static str> {
        let start = self.position;
        let operator = self.one_of(operators);
        self.position = start;
        operator
    }

    /// Left-associative binary operators.
    fn chain(
        &mut self,
        operators: &[&'static str],
        operand: fn(&mut Self) -> Result<Node>,
    ) -> Result<Node> {
        let mut left = operand(self)?;
        while let Some(operator) = self.one_of(operators) {
            left = Node::Binary(operator, left.into(), operand(self)?.into());
        }
        Ok(left)
    }

    fn low_or(&mut self) -> Result<Node> {
        let node = self.chain(&["or"], Self::low_and)?;
        if self.accept("xor") {
            return Err(Unsupported("operator xor".into()));
        }
        Ok(node)
    }

    fn low_and(&mut self) -> Result<Node> {
        self.chain(&["and"], Self::low_not)
    }

    fn low_not(&mut self) -> Result<Node> {
        if self.accept("not") {
            // `not (a) + b` depends on the version of Perl.
            if self.peek() == Some(&Token::Operator("(")) {
                return Err(Unsupported("not followed by a parenthesis".into()));
            }
            return Ok(Node::Unary("!", self.low_not()?.into()));
        }
        self.choice()
    }

    fn choice(&mut self) -> Result<Node> {
        let condition = self.chain(&["||", "//"], Self::and)?;
        if !self.accept("?") {
            return Ok(condition);
        }
        let yes = self.choice()?;
        self.expect(":")?;
        let no = self.choice()?;
        Ok(Node::Choice(condition.into(), yes.into(), no.into()))
    }

    fn and(&mut self) -> Result<Node> {
        self.chain(&["&&"], Self::equality)
    }

    fn equality(&mut self) -> Result<Node> {
        self.comparison(&["==", "!=", "<=>", "eq", "ne", "cmp"], Self::relation)
    }

    fn relation(&mut self) -> Result<Node> {
        self.comparison(
            &["<=", ">=", "<", ">", "lt", "gt", "le", "ge"],
            Self::addition,
        )
    }

    fn comparison(
        &mut self,
        operators: &[&'static str],
        operand: fn(&mut Self) -> Result<Node>,
    ) -> Result<Node> {
        let left = operand(self)?;
        let Some(operator) = self.one_of(operators) else {
            return Ok(left);
        };
        let right = operand(self)?;
        if self.peek_operator(operators).is_none() {
            return Ok(Node::Binary(operator, left.into(), right.into()));
        }
        // `a < b < c` is `a < b && b < c` since Perl 5.32.
        let mut chain = vec![(operator, right)];
        while let Some(operator) = self.one_of(operators) {
            chain.push((operator, operand(self)?));
        }
        if chain.iter().any(|(o, _)| matches!(*o, "<=>" | "cmp")) {
            return Err(Invalid(
                "syntax error: this operator cannot be chained".into(),
            ));
        }
        Ok(Node::Chain(left.into(), chain))
    }

    fn addition(&mut self) -> Result<Node> {
        self.chain(&["+", "-", "."], Self::product)
    }

    fn product(&mut self) -> Result<Node> {
        let node = self.chain(&["*", "/", "%"], Self::unary)?;
        if self.accept("x") {
            return Err(Unsupported("operator x".into()));
        }
        Ok(node)
    }

    fn unary(&mut self) -> Result<Node> {
        match self.one_of(&["!", "-", "+"]) {
            Some("+") => self.unary(),
            Some("-") => match self.unary()? {
                Node::Bareword(word) if word.len() == 1 => {
                    Err(Unsupported(format!("file test -{word}")))
                }
                node => Ok(Node::Unary("-", node.into())),
            },
            Some(operator) => Ok(Node::Unary(operator, self.unary()?.into())),
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<Node> {
        let base = self.primary()?;
        if self.accept("**") {
            // Binds tighter than a sign on its left, but not on its right.
            return Ok(Node::Binary("**", base.into(), self.unary()?.into()));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<Node> {
        let token = self.peek().cloned();
        self.position += 1;
        match token {
            Some(Token::Value(value) | Token::Digits(value)) => Ok(Node::Value(value)),
            Some(Token::Operator("(")) => {
                if self.accept(")") {
                    return Err(Unsupported("empty list".into()));
                }
                let node = self.low_or()?;
                if self.accept(",") {
                    return Err(Unsupported("list".into()));
                }
                self.expect(")")?;
                Ok(node)
            }
            Some(Token::Name(name)) if name == "undef" => self.undef(),
            Some(Token::Name(name)) => {
                let known = Function::find(&name).is_some();
                if self.accept("(") {
                    if !known && is_perl_word(&name) {
                        return Err(Unsupported(format!("function {name}")));
                    }
                    let arguments = self.arguments()?;
                    if Function::find(&name).is_some_and(Function::is_builtin)
                        && arguments.len() > 1
                    {
                        return Err(Invalid(format!("too many arguments for {name}")));
                    }
                    Ok(Node::Call(name, arguments))
                } else if known || is_perl_word(&name) {
                    Err(Unsupported(format!("word {name}")))
                } else {
                    Ok(Node::Bareword(name))
                }
            }
            // `*5` and `%5` are valid Perl, with another meaning.
            Some(Token::Operator(operator @ ("*" | "**" | "%" | "<" | "<=" | "/" | "//"))) => Err(
                Unsupported(format!("operator {operator} without left operand")),
            ),
            Some(token) => Err(Invalid(format!("syntax error near {token:?}"))),
            None => Err(Invalid("syntax error at the end".into())),
        }
    }

    /// AMC writes `undef` in place of a variable without value.
    ///
    /// Perl then tries to read an operand, so that `undef-1` is an error, but
    /// not `1-undef`. It even reads `undef*10` as "erase the symbol `*10`",
    /// which has no value, and rejects `undef*10+1`.
    fn undef(&mut self) -> Result<Node> {
        if self.undef_of_undef() {
            return Ok(Node::UndefOfUndef);
        }
        match self.peek() {
            Some(Token::Operator(operator @ ("*" | "%"))) => {
                let operator = *operator;
                self.position += 1;
                match self.peek() {
                    Some(Token::Name(_)) if operator == "%" => {
                        return Err(Invalid("undeclared variable after undef".into()));
                    }
                    // Erasing a function would change the next formulas.
                    Some(Token::Name(name)) if Function::find(name).is_some() => {
                        return Err(Unsupported("undef followed by a symbol".into()));
                    }
                    Some(Token::Digits(_) | Token::Name(_)) => {}
                    _ => return Err(Invalid("syntax error after undef".into())),
                }
                self.position += 1;
                match self.peek() {
                    Some(Token::Operator("+" | "-" | "." | "*" | "/" | "%" | "**")) => {
                        Err(Invalid("undef cannot apply to an operation".into()))
                    }
                    _ => Ok(Node::Value(Value::Undef)),
                }
            }
            Some(Token::Operator("("))
                if self.tokens.get(self.position + 1) == Some(&Token::Operator(")")) =>
            {
                self.position += 2;
                Ok(Node::Value(Value::Undef))
            }
            Some(
                Token::Operator(
                    "+" | "-" | "/" | "**" | "<" | "<=" | "<=>" | "(" | "!" | "++" | "--",
                )
                | Token::Value(_)
                | Token::Digits(_),
            ) => Err(Invalid("undef cannot apply to a value".into())),
            _ => Ok(Node::Value(Value::Undef)),
        }
    }

    /// Reads `+undef` or `+(undef)` after `undef`.
    fn undef_of_undef(&mut self) -> bool {
        let start = self.position;
        self.accept("+");
        let parentheses = self.accept("(");
        let found = start != self.position
            && self.accept("undef")
            && (!parentheses || self.accept(")"))
            && !matches!(
                self.peek(),
                Some(Token::Operator("+" | "-" | "*" | "/" | "%" | "**"))
            );
        if !found {
            self.position = start;
        }
        found
    }

    fn arguments(&mut self) -> Result<Vec<Node>> {
        let mut arguments = Vec::new();
        let mut low = false;
        while !self.accept(")") {
            if !arguments.is_empty() {
                self.expect(",")?;
                if self.accept(")") {
                    break;
                }
            }
            if self.peek() == Some(&Token::Operator(",")) {
                return Err(Unsupported("empty argument".into()));
            }
            let start = self.position;
            self.choice()?;
            let end = std::mem::replace(&mut self.position, start);
            arguments.push(self.low_or()?);
            // `and` and `or` apply to the whole list.
            low |= self.position != end;
        }
        if low && arguments.len() > 1 {
            return Err(Unsupported("operator on a list".into()));
        }
        Ok(arguments)
    }

    fn expect(&mut self, operator: &str) -> Result<()> {
        if self.accept(operator) {
            Ok(())
        } else {
            Err(Invalid(format!("syntax error: {operator} is missing")))
        }
    }
}
