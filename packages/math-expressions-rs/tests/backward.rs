//! `eval_numeric::formula::backward`: what an input has to be.

use math_expressions::eval_numeric::formula::backward::{solve, Backward, Through};
use math_expressions::eval_numeric::formula::{Formula, Rules, Scratch};
use math_expressions::{equals, EqOptions, Expr, TextToAst, TextToAstOptions};

const NAMES: &[&str] = &["x", "y", "k"];

fn parse(text: &str) -> Expr {
    let mut options = TextToAstOptions::default();
    for f in ["min", "max", "clamp"] {
        options.applied_function_symbols.push(f.to_string());
    }
    TextToAst::new(options).convert(text).unwrap()
}

/// `x` and `y` change and can be written, `k` is 4 and stays.
fn backward(text: &str) -> Option<Backward> {
    let changes = |i| i < 2;
    Backward::compile(&parse(text), NAMES, Rules::AS_WRITTEN, &changes, &changes)
}

/// The input written, and to what, for `text` to be `wanted`.
fn undone(text: &str, wanted: f64) -> Option<(&'static str, f64)> {
    let b = backward(text)?;
    let to = b.eval(&[3.0, 5.0, 4.0, wanted], &mut Scratch::default())?;
    Some((NAMES[b.input], to))
}

#[test]
fn each_step_is_undone() {
    for (text, wanted, x) in [
        ("x", 7.0, 7.0),
        ("2x+1", 11.0, 5.0),
        ("1-x", 11.0, -10.0),
        ("-(x-k)/2", 1.0, 2.0),
        ("k/x", 8.0, 0.5),
        ("x+0.25+0.5", 1.0, 0.25),
        ("sqrt(x)", 3.0, 9.0),
        ("round(x)", 2.6, 3.0),
        ("round(x,1)", 2.66, 2.7),
        ("floor(x)+1", 2.6, 1.0),
        ("abs(x)", 2.0, 2.0),
        ("abs(x)", -2.0, 0.0),
        ("min(x,k)", 9.0, 4.0),
        ("max(k,x,1)", 9.0, 9.0),
        ("clamp(x,0,1)", 9.0, 1.0),
    ] {
        assert_eq!(undone(text, wanted), Some(("x", x)), "{text} to {wanted}");
        // And forward again, where the formula can be worth that.
        let f = Formula::compile(&parse(text), NAMES, Rules::AS_WRITTEN).unwrap();
        let now = f.eval(&[x, 5.0, 4.0], &mut Scratch::default()).val;
        let least = matches!(text, "round(x)" | "round(x,1)" | "floor(x)+1" | "abs(x)")
            || text.starts_with(['m', 'c']);
        assert!(least || (now - wanted).abs() < 1e-12, "{text}: {now}");
    }
}

#[test]
fn there_is_no_answer() {
    // Two that change; a step that has none.
    for text in [
        "x+y", "x+x", "xy", "x/y", "x^2", "exp(x)", "ceil(x)", "sin(x)+k", "k", "2", "x^2+y",
    ] {
        assert!(backward(text).is_none(), "{text}");
    }
    // For these numbers.
    for (text, wanted) in [
        ("(k-4)x", 1.0),
        ("x/(k-4)", 1.0),
        ("k/x", 0.0),
        ("x+1/(k-4)", 1.0),
        ("sqrt(x)", -1.0),
        ("round(x)", f64::INFINITY),
    ] {
        assert_eq!(undone(text, wanted), None, "{text} to {wanted}");
    }
    assert!(undone("2x+1", f64::NAN).unwrap().1.is_nan());
}

#[test]
fn min_writes_the_first_that_can_be() {
    assert_eq!(undone("min(x,y)", 1.0), Some(("x", 1.0)));
    assert_eq!(undone("min(x^2,y)", 1.0), Some(("y", 1.0)));
}

#[test]
fn an_answer_is_mathematics() {
    let x = |s: &str| s == "x";
    let answer = |text: &str, through| solve(&parse(text), &parse("w"), through, &x, &x);
    let solved = answer("2x+y", Through::Arithmetic).unwrap();
    assert_eq!(solved.input, "x");
    assert!(equals(&solved.to, &parse("(w-y)/2"), &EqOptions::default()));
    assert!(answer("k/x", Through::Arithmetic).is_none());
    assert!(answer("round(x)", Through::Arithmetic).is_none());
}
