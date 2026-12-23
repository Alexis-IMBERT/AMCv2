//! Formulas without variables. The results are those of Perl 5.38.

use amc_scoring::evaluate;

fn text(formula: &str) -> Option<String> {
    evaluate(formula).unwrap().map(|value| value.to_string())
}

#[test]
fn evaluates_a_formula() {
    assert_eq!(text("2>0 ? \"+2\" : \"2 (0)\"").as_deref(), Some("+2"));
    assert_eq!(text(r#""a\tb\n\"c\"""#).as_deref(), Some("a\tb\n\"c\""));
    assert_eq!(text("1 +"), None);
    assert!(evaluate("join('/', 1, 2)").is_err());
}

#[test]
fn rounds_a_number() {
    let value = evaluate("200/3").unwrap().unwrap();
    assert_eq!(value.rounded(3), "66.7");
    assert_eq!(value.rounded(1), "7e+01");
}
