//! The planner must find an operand's left neighbours when the operand itself
//! nests calls. It took `sin(sqrt(2))` in `exp(-60)*sin(sqrt(2))` for two
//! operands, planned the product from the wrong magnitudes, and certified
//! digits that were 1.5% off.
//!
//! Reference values are from mpmath, at 3000 bits.

use math_expressions::eval_numeric::certified_digits::{
    compile, eval_tape, evaluate_to_precision, Precise,
};
use math_expressions::{evaluate_to_constant, Expr, TextToAst, TextToAstOptions};

fn parse(s: &str) -> Expr {
    TextToAst::new(TextToAstOptions::default())
        .convert(s)
        .unwrap_or_else(|e| panic!("parse {s:?}: {e}"))
}

/// Evaluate the operands in the order written, without canonical sorting.
fn as_written(s: &str, digits: usize) -> Precise {
    let tape = compile(&parse(s)).unwrap_or_else(|e| panic!("compile {s:?}: {e:?}"));
    eval_tape(&tape, &[], digits)
}

fn assert_close(s: &str, got: Precise, re: f64, im: f64) {
    let (a, b) = got
        .to_complex_f64()
        .unwrap_or_else(|| panic!("{s}: {got:?}"));
    let err = (a - re).hypot(b - im) / re.hypot(im);
    assert!(err < 1e-14, "{s}: got {a:e} + {b:e} i, off by {err:e}");
}

#[test]
fn a_tiny_factor_beside_a_nested_call() {
    let (s, want) = ("exp(-60)*sin(sqrt(2))", 8.649_383_137_110_498e-27);
    assert_close(s, evaluate_to_precision(&parse(s), 20), want, 0.0);
    let v = evaluate_to_constant(&parse(s)).unwrap();
    assert!((v.re / want - 1.0).abs() < 1e-14, "{s}: {v:?}");
}

#[test]
fn products_find_every_operand() {
    for (s, want) in [
        ("exp(-60)*sin(sqrt(2))", 8.649_383_137_110_498e-27),
        ("sin(sqrt(2))*exp(-60)", 8.649_383_137_110_498e-27),
        (
            "exp(-60)*sin(sqrt(2))*exp(-20)*cos(sin(1))",
            1.187_979_134_790_195e-35,
        ),
        (
            "exp(-60)*exp(-30)*sin(cos(sqrt(2)))",
            1.272_631_862_297_105e-40,
        ),
        ("exp(-60)*sin(cos(exp(sin(1))))", -5.512_107_207_288_551e-27),
        ("exp(-60)*(sqrt(2)+sin(sqrt(3)))", 2.102_648_571_959_766e-26),
        ("exp(-40)*log(sin(1))", -7.332_818_599_415_654e-19),
    ] {
        assert_close(s, as_written(s, 20), want, 0.0);
    }
}

#[test]
fn powers_find_their_base() {
    for (s, want) in [
        ("exp(-60)^(sin(sqrt(2)))", 1.824_408_195_999_762e-26),
        ("exp(-60)^(cos(sin(sqrt(2))))", 4.505_970_869_785_204e-15),
        ("(pi*10^(-30))^(sin(cos(1)))", 6.666_130_042_236_631e-16),
    ] {
        assert_close(s, as_written(s, 20), want, 0.0);
    }
}

#[test]
fn complex_products_find_every_operand() {
    let x = 8.649_383_137_110_498e-27;
    for (s, re, im) in [
        ("i*exp(-60)*sin(sqrt(2))", 0.0, x),
        ("exp(-60)*(1+i)*sin(sqrt(2))", x, x),
    ] {
        assert_close(s, as_written(s, 20), re, im);
    }
}

/// Right before the fix too: guards the lookup of a single operand, which the
/// fix rewrote. Here the operand is far smaller than the first op inside it.
#[test]
fn a_single_operand_is_found() {
    for (s, re, im) in [
        ("sin(exp(-30))^3", 8.194_012_623_990_515e-40, 0.0),
        ("log(pi*10^(-30))", -67.932_822_903_971_97, 0.0),
        ("i*sin(exp(-60))^3", 0.0, 6.714_184_288_211_593e-79),
        ("i*sqrt(sin(exp(-100)))", 0.0, 1.928_749_847_963_917_8e-22),
    ] {
        assert_close(s, as_written(s, 20), re, im);
    }
}

/// The base underflows to zero as an `f64`, so the logarithm the planner takes
/// of it is infinite. That overflowed the planned scale.
#[test]
fn a_power_of_an_underflowed_base_does_not_panic() {
    let s = "exp(-800)^(sqrt(2))";
    assert!(matches!(as_written(s, 5), Precise::Unknown(_)), "{s}");
}
