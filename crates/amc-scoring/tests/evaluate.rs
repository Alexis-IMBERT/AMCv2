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
    // As in the verdict of a question.
    let verdict = r#"sprintf("%.1f/%d", 2/3, 2) . (1 > 2 ? " !" : "")"#;
    assert_eq!(text(verdict).as_deref(), Some("0.7/2"));
    assert!(evaluate("rindex('a', 'b')").is_err());
    assert!(evaluate("'a' x 1e12").is_err());
    assert!(evaluate("sprintf('%999999999d', 1)").is_err());
}

#[test]
fn rounds_a_number() {
    let value = evaluate("200/3").unwrap().unwrap();
    assert_eq!(value.rounded(3), "66.7");
    assert_eq!(value.rounded(1), "7e+01");
}

/// Without optimization, the program needs more stack than a test has.
#[test]
fn deep_formulas() {
    let thread = std::thread::Builder::new().stack_size(16 << 20);
    let test = thread.spawn(refuses_a_formula_that_would_overflow_the_stack);
    test.unwrap().join().unwrap();
}

fn refuses_a_formula_that_would_overflow_the_stack() {
    let around = |open: &str, close: &str, n| format!("{}1{}", open.repeat(n), close.repeat(n));
    for (open, close) in [
        ("(", ")"),
        ("abs(", ")"),
        ("abs ", ""),
        ("- ", ""),
        ("+ ", ""),
        ("!", ""),
        ("not ", ""),
        ("not(", ")"),
        ("1?", ":0"),
        ("1?0:", ""),
        ("1**", ""),
        ("1+", ""),
        ("1,", ""),
        ("1.(", ")"),
    ] {
        assert!(evaluate(&around(open, close, 20)).is_ok(), "{open}");
        assert!(evaluate(&around(open, close, 100_000)).is_err(), "{open}");
    }
    // The deepest and longest formulas that are accepted.
    assert_eq!(text(&around("(", ")", 100)).as_deref(), Some("1"));
    assert_eq!(text(&around("1+", "", 499)).as_deref(), Some("500"));
    // The time does not double at each level.
    assert_eq!(text(&around("- ", "", 100)).as_deref(), Some("1"));
    assert_eq!(text(&around("(", "<2<3)", 100)).as_deref(), Some("1"));
    assert!(evaluate(&around("(undef,", ")", 100)).is_ok());
}
