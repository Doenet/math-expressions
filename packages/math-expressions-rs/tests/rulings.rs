//! The agreed cases of `eval_numeric::rulings`, run against the evaluators.
//!
//! What [`evaluate_fast_f64`] and [`evaluate_many`] return is fixed: the
//! JavaScript library and its users depend on it. So each has the cases it
//! answers otherwise listed by name, and the list must be exact.

use math_expressions::eval_numeric::formula::{Formula, Rules, Scratch};
use math_expressions::eval_numeric::rulings::{Ruling, RULINGS};
use math_expressions::{evaluate_fast_f64, evaluate_many, Expr, TextToAst};
use std::collections::HashMap;

fn parse(text: &str) -> Expr {
    TextToAst::new(Default::default()).convert(text).unwrap()
}

/// The names of the cases `value` answers otherwise.
fn failing(value: impl Fn(&Expr, f64) -> f64) -> Vec<String> {
    RULINGS
        .iter()
        .filter(|r| !r.worth.is(value(&parse(r.formula), r.at)))
        .map(Ruling::name)
        .collect()
}

/// The cases both evaluators answer otherwise.
const DIFFER: &[&str] = &[
    "abs(sqrt(x)) at -4",
    "abs(sqrt(-4)) at 0",
    "sqrt(x)^2 at -2",
    "sin(arcsin(x)) at 2",
    "1/x-1/x at 0",
    "0*x^(-1) at 0",
    "x/x at 0",
    "x^0 at 0",
    "e^(log(x)) at -2",
    "log(x)/log(x) at 0",
    "floor(100x) at 0.29",
    "ceil(100x) at 0.07",
    "mod(x,0.1) at 0.3",
    "round(100x) at 1.005",
    "(-8)^x at 0.3333333333333333",
    "1/x at 0",
    "-1/x at 0",
    "log(x) at 0",
    "-log10(x) at 0",
    "log_2(x)+1 at 0",
    "csc(x) at 0",
    "cot(x) at 0",
    "arccot(x) at 0",
    "log_2(x) at 8",
    "x! at 5",
];

#[test]
fn evaluate_fast_f64_differs_in_the_cases_listed() {
    let got = failing(
        |e, x| match evaluate_fast_f64(e, &HashMap::from([("x".to_string(), x)])) {
            Some(z) if z.im.abs() <= 1e-10 * z.re.abs().max(1.0) => z.re,
            _ => f64::NAN,
        },
    );
    assert_eq!(got, DIFFER);
}

#[test]
fn evaluate_many_differs_in_the_cases_listed() {
    let got = failing(|e, x| evaluate_many(e, "x", &[x])[0]);
    // Its `100*1.005` is rounded, where the other multiplies exactly.
    let mut want = DIFFER.to_vec();
    want.insert(14, "round(100*1.005) at 0");
    // Its `1/log(x)` has no value at 0, where the other's is 0.
    let after = want.iter().position(|&c| c == "log_2(x)+1 at 0").unwrap();
    want.insert(after + 1, "1/log(x) at 0");
    assert_eq!(got, want);
}

/// `x^200` is past what a float holds, so the difference of two is none.
const TOO_LARGE: &[&str] = &["x^200-x^200 at 100"];

#[test]
fn a_formula_answers_every_case_a_float_can() {
    let got = failing(|e, x| {
        let f = Formula::compile(e, &["x"], Rules::AS_WRITTEN).unwrap();
        f.eval(&[x], &mut Scratch::default()).val
    });
    assert_eq!(got, TOO_LARGE);
}

#[test]
fn a_formula_answers_the_same_for_many_points() {
    let got = failing(|e, x| {
        let f = Formula::compile(e, &["x"], Rules::AS_WRITTEN).unwrap();
        let mut out = [0.0; 3];
        f.eval_many(&[7.0], 0, &[1.5, x, 2.5], &mut out, &mut Scratch::default());
        out[1]
    });
    assert_eq!(got, TOO_LARGE);
}
