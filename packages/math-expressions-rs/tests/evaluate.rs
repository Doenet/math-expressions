//! Numeric evaluation: `evaluate` (complex-principal, with bindings) and
//! `evaluate_to_constant` (simplify-then-eval). Expected values verified against
//! `me.evaluate` / `me.evaluate_to_constant`.

use math_expressions::{
    evaluate_fast_f64, evaluate_to_constant, evaluate_to_precision, Expr, TextToAst,
    TextToAstOptions,
};
use std::collections::HashMap;

fn parse(s: &str) -> Expr {
    TextToAst::new(TextToAstOptions::default())
        .convert(s)
        .unwrap_or_else(|e| panic!("parse {s:?}: {e}"))
}

fn binds(pairs: &[(&str, f64)]) -> HashMap<String, f64> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

/// Assert an evaluation equals `(re, im)` within tolerance.
fn approx(got: Option<num_complex::Complex64>, re: f64, im: f64) {
    let v = got.expect("expected a value, got None");
    assert!(
        (v.re - re).abs() < 1e-9 && (v.im - im).abs() < 1e-9,
        "got {v:?}, expected ({re}, {im})",
    );
}

#[test]
fn evaluate_real() {
    approx(
        evaluate_fast_f64(&parse("x^2"), &binds(&[("x", 3.0)])),
        9.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("x + y"), &binds(&[("x", 1.0), ("y", 2.0)])),
        3.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("sin(x)"), &binds(&[("x", 0.0)])),
        0.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("abs(x)"), &binds(&[("x", -3.0)])),
        3.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("exp(x)"), &binds(&[("x", 0.0)])),
        1.0,
        0.0,
    );
}

#[test]
fn evaluate_branch_choice() {
    // An odd root of a negative real is the *real* root — the branch
    // `simplify`'s radical cluster and `cbrt`/`nthroot` take, so every
    // spelling of the same root evaluates to the same number (see
    // `tests/odd_root_real_branch.rs`). This diverges from mathjs, which
    // answers the principal `1 + i√3` here.
    approx(
        evaluate_fast_f64(&parse("x^(1/3)"), &binds(&[("x", -8.0)])),
        -2.0,
        0.0,
    );
    // Even roots have no real branch and stay principal, matching mathjs.
    approx(
        evaluate_fast_f64(&parse("sqrt(x)"), &binds(&[("x", -4.0)])),
        0.0,
        2.0,
    );
}

#[test]
fn evaluate_none_cases() {
    assert!(evaluate_fast_f64(&parse("x^2"), &binds(&[])).is_none()); // unbound
    assert!(evaluate_fast_f64(&parse("x/y"), &binds(&[("x", 1.0), ("y", 0.0)])).is_none());
    // 1/0
}

#[test]
fn evaluate_mod_floored_matches_mathjs() {
    // mathjs `mod` is floored division: the result takes the sign of the
    // divisor, unlike Rust `rem_euclid` (always non-negative).
    approx(
        evaluate_fast_f64(&parse("mod(5, -3)"), &binds(&[])),
        -1.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("mod(-5, 3)"), &binds(&[])),
        1.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("mod(5, 3)"), &binds(&[])),
        2.0,
        0.0,
    );
    approx(
        evaluate_fast_f64(&parse("mod(-5, -3)"), &binds(&[])),
        -2.0,
        0.0,
    );
    // mathjs defines `mod(x, 0) = x` (not NaN).
    approx(
        evaluate_fast_f64(&parse("mod(5, 0)"), &binds(&[])),
        5.0,
        0.0,
    );
}

#[test]
fn evaluate_to_constant_cases() {
    approx(evaluate_to_constant(&parse("2 + 3")), 5.0, 0.0);
    approx(evaluate_to_constant(&parse("sin(pi/2)")), 1.0, 0.0);
    approx(evaluate_to_constant(&parse("sqrt(2)")), 2f64.sqrt(), 0.0);
    approx(evaluate_to_constant(&parse("2^10")), 1024.0, 0.0);
    approx(
        evaluate_to_constant(&parse("e^2")),
        std::f64::consts::E.powi(2),
        0.0,
    );
    // Real-domain reduction via simplify (contrast `evaluate`'s complex branch).
    approx(evaluate_to_constant(&parse("(-8)^(1/3)")), -2.0, 0.0);
    // Genuinely complex constant.
    approx(
        evaluate_to_constant(&parse("log(-1)")),
        0.0,
        std::f64::consts::PI,
    );
    // Not a constant at all — a free variable has no value to report.
    assert!(evaluate_to_constant(&parse("x + 1")).is_none());
    // Non-finite, but *known*: `±∞` is reported as the value it is, so that a
    // caller can tell an unbounded endpoint from an undecidable one
    // (DOENET_INTEGRATION item 1). An indeterminate form is *also* a computed
    // value — NaN — for the same reason: `None` crosses to JS as `null`, which
    // coerces to `0`, so declining would report an undefined result as a real
    // point at the origin.
    // (Compared exactly rather than through `approx`, whose `|v − re|` is NaN
    // when both sides are infinite.)
    assert_eq!(
        evaluate_to_constant(&parse("1/0")).map(|v| v.re),
        Some(f64::INFINITY)
    );
    assert!(evaluate_to_constant(&parse("0/0")).is_some_and(|v| v.re.is_nan()));
}

/// A closed expression whose certified digits don't depend on an inner
/// constant: in `2^(e^(-500))` the value is 1 to over 200 digits, so the
/// planner asks for `e` at a coarse, positive scale. The kernels then built
/// `1 << (−p) as u32` with `p > 0`, a wrapped shift of about four billion
/// bits, and the evaluation never returned (found by DoenetML's fuzzer,
/// Doenet/DoenetML#3282). Each must come back, as 1.
#[test]
fn evaluate_to_constant_with_a_negligible_inner_constant_returns() {
    for s in [
        "2^(e^(-500))",
        "3^(pi^(-400))",
        "e^(e^(-500))",
        "pi^(e^(-800))",
    ] {
        approx(evaluate_to_constant(&parse(s)), 1.0, 0.0);
    }
}

/// Assert an evaluation equals `(re, im)` to within a few units of f64 accuracy.
fn approx_relative(s: &str, re: f64, im: f64) {
    let v = evaluate_to_constant(&parse(s)).unwrap_or_else(|| panic!("{s}: no value"));
    let err = (v.re - re).hypot(v.im - im) / re.hypot(im);
    assert!(err < 1e-14, "{s}: got {v:?}, off by {err:e}");
}

/// The partial product `pi*e` was rounded as if nothing followed it, and the
/// error was then multiplied by the large factors after it. References: mpmath.
#[test]
fn a_complex_product_allows_for_the_factors_still_to_come() {
    let x = 6.170_789_547_980_493e87;
    for (s, re, im) in [
        (
            "pi*e*(3+i)^60",
            7.669_118_155_725_538e30,
            3.756_552_582_810_872e30,
        ),
        ("pi*e*(1+i)*exp(200)", x, x),
        // A small factor, then a large one: only those still to come count.
        (
            "pi*e*exp(-200)*(9+i)^60",
            2.876_082_743_043_671_3e-29,
            1.070_263_011_982_676e-29,
        ),
        // The large factor is purely imaginary.
        ("pi*e*(1+i)^210", 0.0, 3.464_127_748_211_744e32),
    ] {
        approx_relative(s, re, im);
    }
}

/// Small values an f64 can hold, down to the subnormal ones, came back as 0:
/// the power of two scaling the mantissa underflowed on its own.
#[test]
fn evaluate_to_constant_keeps_small_values() {
    approx_relative("exp(-690)", 2.171_738_281_389_827e-300, 0.0);
    approx_relative("exp(-700)", 9.859_676_543_759_77e-305, 0.0);
    approx_relative("i*exp(-700)", 0.0, 9.859_676_543_759_77e-305);
    // The nearest f64 to 2.0322308024242931e-313, which has 36 bits left.
    let v = evaluate_to_constant(&parse("exp(-720)")).unwrap();
    assert_eq!(v.re, 2.032_230_802_4e-313);
    // A mantissa of over 900 bits is shortened first, on a separate path.
    let v = evaluate_to_precision(&parse("exp(-700)"), 300).to_f64();
    assert_eq!(v, Some(9.859_676_543_759_77e-305));
    // Below the smallest f64.
    let v = evaluate_to_constant(&parse("exp(-750)")).unwrap();
    assert_eq!(v.re, 0.0);
}
