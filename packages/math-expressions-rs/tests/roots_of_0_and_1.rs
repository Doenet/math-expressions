//! A root of 0 or 1 simplifies to that number, as in version 2.

use math_expressions::{simplify, to_text, TextOpts, TextToAst};

fn simplified(text: &str) -> String {
    let e = TextToAst::new(Default::default()).convert(text).unwrap();
    to_text(&simplify(&e), &TextOpts::default())
}

#[test]
fn a_root_of_0_or_1_is_that_number() {
    for (text, simple) in [
        ("sqrt(1)", "1"),
        ("sqrt(0)", "0"),
        ("cbrt(1)", "1"),
        ("cbrt(0)", "0"),
        ("nthroot(1,4)", "1"),
        ("nthroot(0,5)", "0"),
        ("sqrt(sqrt(1))", "1"),
        ("sqrt(1.0)", "1"),
        ("sqrt(x-x)", "0"),
        ("sqrt(0)+x", "x"),
        ("sqrt(9-8)+x", "x + 1"),
        ("(3+sqrt(9-8))/2", "2"),
        ("x/sqrt(1)", "x"),
        ("sqrt(1)sqrt(x)", "sqrt(x)"),
        ("x sqrt(0)", "0"),
        ("sqrt(y+sqrt(1))", "sqrt(y + 1)"),
        ("f(sqrt(1))", "f(1)"),
    ] {
        assert_eq!(simplified(text), simple, "{text}");
    }
}

#[test]
fn a_root_of_0_is_0_before_anything_cancels() {
    assert_eq!(simplified("sqrt(0)/sqrt(0)"), "NaN");
    assert_eq!(simplified("1/sqrt(0)"), "∞");
}

#[test]
fn other_roots_and_powers_stay_as_they_were() {
    for (text, simple) in [
        ("nthroot(1,n)", "nthroot(1, n)"),
        ("sqrt(2)", "sqrt(2)"),
        ("sqrt(8)", "2 sqrt(2)"),
        ("sqrt(x^2)", "sqrt(x^2)"),
        ("sqrt(-1)", "i"),
        ("x^0", "1"),
        ("0^0", "NaN"),
        ("1^infinity", "NaN"),
    ] {
        assert_eq!(simplified(text), simple, "{text}");
    }
}
