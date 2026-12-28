//! An exponential far below the precision asked for must not be computed at a
//! scale coarser than its own constants. `1+exp(-560)` asked `ln 2` for a
//! positive scale, the shift amount wrapped to about 2^32, and the evaluation
//! ran out of memory.

use math_expressions::{evaluate_to_constant, TextToAst, TextToAstOptions};

fn constant(s: &str) -> f64 {
    let expr = TextToAst::new(TextToAstOptions::default())
        .convert(s)
        .unwrap_or_else(|e| panic!("parse {s:?}: {e}"));
    let v = evaluate_to_constant(&expr).unwrap_or_else(|| panic!("{s} has no constant value"));
    assert_eq!(v.im, 0.0, "{s} came back complex: {v:?}");
    v.re
}

#[test]
fn a_tiny_exponential_beside_a_number_vanishes() {
    for s in ["1+exp(-560)", "exp(-560)+1", "1-exp(-300)", "1-exp(-560)"] {
        assert_eq!(constant(s), 1.0, "{s}");
    }
}

#[test]
fn a_tiny_exponential_alone_keeps_its_value() {
    for (s, x) in [("exp(-300)", -300.0_f64), ("exp(-560)", -560.0)] {
        let want = x.exp();
        assert!((constant(s) - want).abs() <= want * 1e-13, "{s}");
    }
}

#[test]
fn an_exponential_near_the_precision_still_counts() {
    for (s, want) in [
        ("1+exp(-30)", 1.0 + (-30.0_f64).exp()),
        ("exp(-560)*exp(560)", 1.0),
        ("(1+exp(-560)-1)*exp(560)", 1.0),
    ] {
        assert!((constant(s) - want).abs() <= 1e-13, "{s}: {}", constant(s));
    }
}
