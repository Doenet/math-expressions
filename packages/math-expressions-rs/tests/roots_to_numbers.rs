//! Roots that simplify to a number, as in version 2: of 0 and 1, of an index
//! that is 1, negative or a fraction, and of a large perfect power.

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

#[test]
fn a_root_of_any_index_that_is_a_number_is_that_number() {
    for (text, simple) in [
        ("nthroot(8,-3)", "1/2"),
        ("nthroot(4,-2)", "1/2"),
        ("nthroot(1/4,-2)", "2"),
        ("nthroot(1,-3)", "1"),
        ("nthroot(5,-1)", "1/5"),
        ("x nthroot(8,-3)", "x/2"),
        ("nthroot(5,1)", "5"),
        ("nthroot(-2,1)", "-2"),
        ("nthroot(pi,1)", "π"),
        ("nthroot(4,1/2)", "16"),
        ("nthroot(4,0.5)", "16"),
        ("nthroot(-2,1/2)", "4"),
        ("nthroot(4,2/3)", "8"),
        ("nthroot(4,-1/2)", "1/16"),
        // Of no exact value, or none agreed.
        ("nthroot(8,-2)", "nthroot(8, -2)"),
        ("nthroot(2,2/3)", "nthroot(2, 2/3)"),
        ("nthroot(0,-3)", "nthroot(0, -3)"),
        ("nthroot(-4,-2)", "nthroot(-4, -2)"),
        ("nthroot(-8,-3)", "nthroot(-8, -3)"),
        ("nthroot(1,0)", "nthroot(1, 0)"),
        ("nthroot(x,1)", "nthroot(x, 1)"),
    ] {
        assert_eq!(simplified(text), simple, "{text}");
    }
}

#[test]
fn a_root_of_a_large_perfect_power_is_taken() {
    for (root, number) in [
        ("sqrt(10^40)", "10^20"),
        ("sqrt(9*10^40)", "3*10^20"),
        ("sqrt(2^70)", "2^35"),
        ("nthroot(10^40,4)", "10^10"),
        ("cbrt(10^60)", "10^20"),
        ("cbrt(-10^60)", "-10^20"),
    ] {
        assert_eq!(simplified(root), simplified(number), "{root}");
    }
    assert!(simplified("sqrt(10^40+1)").starts_with("sqrt("));
}
