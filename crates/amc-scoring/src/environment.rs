//! Variables and directives of a question, like `AMC::ScoringEnv`.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use crate::{
    Unsupported,
    directives::{self, Directive},
    expression::{self, Failure},
    value::Value,
};

/// Whose answers are scored. Each variable has one value for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answers {
    Student,
    Perfect,
}

#[derive(Debug, Clone)]
struct Variable {
    value: Value,
    read_only: bool,
}

#[derive(Debug)]
struct Definition {
    /// `None` is an undefined value, not an empty formula.
    formula: Option<String>,
    rank: usize,
    value: Option<Value>,
}

type Variables = BTreeMap<String, Rc<RefCell<[Option<Variable>; 2]>>>;

/// AMC copies environments without copying what they contain. A strategy
/// shared by all questions is therefore evaluated once, with the variables of
/// the first question that uses it. The `Rc`s keep this behavior.
#[derive(Debug, Clone)]
pub(crate) struct Environment {
    variables: Rc<RefCell<Variables>>,
    global: Rc<RefCell<Variables>>,
    directives: BTreeMap<String, Rc<RefCell<Definition>>>,
    answers: Answers,
    /// Number of errors since [`Self::clear_errors`].
    errors: usize,
    /// Wrong formulas. Common to all copies.
    warnings: Rc<RefCell<Vec<String>>>,
}

/// Which directives [`Environment::set_variables`] applies, in this order.
const ACTIONS: [&str; 5] = ["default", "set", "setx", "setglobal", "requires"];

impl Environment {
    pub fn new(strategy: &str) -> Self {
        let variables = Rc::<RefCell<Variables>>::default();
        let mut environment = Self {
            global: variables.clone(),
            variables,
            directives: BTreeMap::new(),
            answers: Answers::Student,
            errors: 0,
            warnings: Rc::default(),
        };
        environment.add_directives(strategy);
        environment
    }

    /// Environment of a question. Its global variables are those of `self`.
    pub fn for_question(&self) -> Self {
        Self {
            global: self.variables.clone(),
            ..self.for_answer()
        }
    }

    pub fn for_answer(&self) -> Self {
        Self {
            variables: Rc::new(RefCell::new(self.variables.borrow().clone())),
            errors: 0,
            ..self.clone()
        }
    }

    pub fn set_answers(&mut self, answers: Answers) {
        if self.answers != answers {
            self.forget_values();
        }
        self.answers = answers;
    }

    pub fn forget_values(&self) {
        for directive in self.directives.values() {
            directive.borrow_mut().value = None;
        }
    }

    pub fn clear_errors(&mut self) {
        self.errors = 0;
    }

    pub fn has_errors(&self) -> bool {
        self.errors > 0
    }

    pub fn take_warnings(&self) -> Vec<String> {
        self.warnings.take()
    }

    pub fn set(&mut self, name: &str, value: impl Into<Value>) {
        self.set_variable(name, value.into(), true, false, false);
    }

    fn set_variable(
        &mut self,
        name: &str,
        value: Value,
        read_only: bool,
        overwrite: bool,
        global: bool,
    ) {
        let map = if global {
            &self.global
        } else {
            &self.variables
        };
        let variable = map.borrow_mut().entry(name.into()).or_default().clone();
        let slot = &mut variable.borrow_mut()[self.answers as usize];
        if !overwrite && slot.as_ref().is_some_and(|v| v.read_only) {
            self.errors += 1;
        } else {
            *slot = Some(Variable { value, read_only });
        }
    }

    fn get(&self, name: &str) -> Option<Value> {
        let variables = self.variables.borrow();
        let slots = variables.get(name)?.borrow();
        slots[self.answers as usize]
            .as_ref()
            .map(|variable| variable.value.clone())
    }

    pub fn variable(&self, name: &str) -> Value {
        self.get(name).unwrap_or_default()
    }

    /// Applies the directives of the question: `set.X=…`, `default.X=…`…
    pub fn set_variables(&mut self, with_global: bool) -> Result<(), Unsupported> {
        let mut definitions: Vec<_> = self
            .directives
            .iter()
            .map(|(key, d)| {
                let d = d.borrow();
                (d.rank, key.clone(), d.formula.clone())
            })
            .collect();
        definitions.sort();
        let definitions: Vec<_> = definitions.into_iter().map(|(_, k, f)| (k, f)).collect();
        self.apply(&ACTIONS, &definitions, with_global)
    }

    /// Applies the directives of a ticked answer.
    pub fn set_variables_from(
        &mut self,
        strategy: &str,
        with_global: bool,
    ) -> Result<(), Unsupported> {
        let definitions: Vec<_> = directives::parse(strategy)
            .into_iter()
            .filter_map(|directive| match directive {
                Directive::Named(key, value) => Some((key, Some(value))),
                Directive::Plain(_) => None,
            })
            .collect();
        self.apply(&["set", "setx", "setglobal"], &definitions, with_global)
    }

    fn apply(
        &mut self,
        actions: &[&str],
        definitions: &[(String, Option<String>)],
        with_global: bool,
    ) -> Result<(), Unsupported> {
        for action in actions {
            if *action == "setglobal" && !with_global {
                continue;
            }
            for (key, formula) in definitions {
                let name = key.strip_prefix(action).and_then(|n| n.strip_prefix('.'));
                let Some(name) = name else { continue };
                let formula = formula.as_deref();
                match *action {
                    "requires" => self.errors += usize::from(self.get(name).is_none()),
                    "default" if self.get(name).is_some() => {}
                    _ => {
                        let value = self.evaluate(formula)?;
                        let global = *action == "setglobal";
                        let overwrite = global || *action == "setx";
                        self.set_variable(name, value, *action != "default", overwrite, global);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn add_directives(&mut self, strategy: &str) {
        for directive in directives::parse(strategy) {
            match directive {
                Directive::Named(key, value) => self.define(&key, Some(value)),
                Directive::Plain(value) => self.define("_PLAIN_", Some(value)),
            }
        }
    }

    /// Replaces a directive by a value already computed.
    ///
    /// Like AMC, the value is written as text, then read again as a formula.
    pub fn set_directive(&mut self, key: &str, value: &Value) {
        self.define(key, value.is_defined().then(|| value.to_string()));
    }

    fn define(&mut self, key: &str, formula: Option<String>) {
        let ranks = self.directives.values().map(|d| d.borrow().rank);
        let definition = Definition {
            formula,
            rank: ranks.max().unwrap_or(0) + 1,
            value: None,
        };
        self.directives
            .insert(key.into(), Rc::new(RefCell::new(definition)));
    }

    pub fn has_directive(&self, key: &str) -> bool {
        self.directives.contains_key(key)
    }

    pub fn formula(&self, key: &str) -> Option<String> {
        self.directives.get(key)?.borrow().formula.clone()
    }

    /// Value of a directive, undefined if it does not exist.
    pub fn directive(&mut self, key: &str) -> Result<Value, Unsupported> {
        let Some(directive) = self.directives.get(key).cloned() else {
            return Ok(Value::Undef);
        };
        if let Some(value) = &directive.borrow().value {
            return Ok(value.clone());
        }
        let value = self.evaluate(directive.borrow().formula.as_deref())?;
        directive.borrow_mut().value = Some(value.clone());
        Ok(value)
    }

    pub fn evaluate(&mut self, formula: Option<&str>) -> Result<Value, Unsupported> {
        let formula = match formula {
            None => return Ok(Value::Undef),
            Some("") => return Ok(Value::Text(String::new())),
            Some(formula) => formula,
        };
        let mut text = formula.to_owned();
        for name in self.variables.borrow().keys() {
            // Most formulas use few variables.
            if name.contains('.') || text.contains(name.as_str()) {
                text = expression::substitute(&text, name, &self.variable(name));
            }
        }
        match expression::evaluate(&text) {
            Ok(value) => Ok(value),
            Err(Failure::Invalid(reason)) => {
                self.errors += 1;
                let warning = format!("{formula:?} ({text:?}): {reason}");
                let mut warnings = self.warnings.borrow_mut();
                if !warnings.contains(&warning) {
                    warnings.push(warning);
                }
                Ok(Value::Undef)
            }
            Err(Failure::Unsupported(reason)) => Err(Unsupported {
                formula: text,
                reason,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use serde_json::Value as Json;

    use super::*;

    /// Formulas evaluated by AMC's own code: see `tools/reference`.
    #[test]
    fn formulas_have_the_same_value_as_with_amc() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/formulas.jsonl");
        let mut unsupported = Vec::new();
        let mut different = Vec::new();
        for line in fs::read_to_string(file).unwrap().lines() {
            let case: Json = serde_json::from_str(line).unwrap();
            let mut environment = Environment::new("");
            for (name, value) in case["variables"].as_object().unwrap() {
                let value = value.as_str().map(|v| Value::Text(v.into()));
                environment.set(name, value.unwrap_or_default());
            }
            let formula = case["formula"].as_str().unwrap();
            let Ok(value) = environment.evaluate(Some(formula)) else {
                unsupported.push(formula.to_owned());
                continue;
            };
            let value = value.is_defined().then(|| value.to_string());
            if (value.as_deref(), environment.has_errors())
                != (case["value"].as_str(), case["error"] == true)
            {
                different.push(format!("{value:?} instead of {line}"));
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
        assert_eq!(unsupported, UNSUPPORTED, "{unsupported:#?}");
    }

    /// Accepted by Perl, but not handled: marking stops with an error.
    const UNSUPPORTED: &[&str] = &[
        "min 3,1",
        "abs -2",
        "1,2",
        "1.5.2",
        "3;",
        "3 ; 4",
        "1 # c",
        "0x10",
        "(1,2)",
        "max((1,2),3)",
        "1 xor 1",
        "x",
        "2 x 3",
        "int()",
        "int 7/2",
        "not(1)+1",
        "not (0) + 1",
        "* 5",
        "()",
        "1 =~ 1",
        "5 & 3",
        "1,",
        "min(,1)",
        "max(1,,2)",
        "undef*10,3",
        "undef=~3",
        "undef,3",
        "undef x 3",
    ];
}
