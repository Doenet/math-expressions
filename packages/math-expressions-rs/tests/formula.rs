//! `eval_numeric::formula`: an expression evaluated as written.

use math_expressions::eval_numeric::formula::{Formula, Missing, NotAFormula, Rules, Scratch};
use math_expressions::{
    evaluate_fast_f64, evaluate_to_precision, substitute, Expr, Number, TextToAst, TextToAstOptions,
};
use std::collections::HashMap;

fn parse(text: &str) -> Expr {
    let mut options = TextToAstOptions::default();
    for f in ["min", "max", "clamp"] {
        options.applied_function_symbols.push(f.to_string());
    }
    TextToAst::new(options).convert(text).unwrap()
}

fn compile(text: &str, rules: Rules) -> Formula {
    Formula::compile(&parse(text), &["x"], rules).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn at(text: &str, x: f64) -> f64 {
    compile(text, Rules::AS_WRITTEN)
        .eval(&[x], &mut Scratch::default())
        .val
}

/// Every function a numeric formula of a DoenetML document may call.
const CALLS: &[&str] = &[
    "round(x)",
    "floor(x)",
    "min(x,1)",
    "max(x,1,2)",
    "clamp(x,0,1)",
    "mod(x,0.7)",
    "sqrt(x)",
    "cbrt(x)",
    "abs(x)",
    "sign(x)",
    "ceil(x)",
    "exp(x)",
    "log(x)",
    "log10(x)",
    "sin(x)",
    "cos(x)",
    "tan(x)",
    "sec(x)",
    "csc(x)",
    "cot(x)",
    "asin(x)",
    "acos(x)",
    "atan(x)",
    "asec(x)",
    "acsc(x)",
    "acot(x)",
    "sinh(x)",
    "cosh(x)",
    "tanh(x)",
    "sech(x)",
    "csch(x)",
    "coth(x)",
    "asinh(x)",
    "acosh(x)",
    "atanh(x)",
    "acoth(x)",
    "acsch(x)",
    "asech(x)",
    "erf(x)",
    "x!",
    "arg(x)",
    "re(x)",
    "im(x)",
    "atan2(x,2)",
    "nPr(x,2)",
    "nCr(x,2)",
    "nthroot(x,3)",
];

/// Formulas of more than one step.
const FORMULAS: &[&str] = &[
    "3x+1",
    "3x^2-2x+1",
    "x^5-x^3/7+2.5",
    "sin(x)^2+cos(x)^2",
    "sin^2(x)",
    "e^(-x^2)",
    "e^x",
    "x^0.3",
    "x^(2/3)",
    "x^(-3)",
    "x^x",
    "log_3(x)",
    "1/(1+x^2)",
    "sqrt(1-x^2)",
    "|x-1|/(x-1)",
    "floor(x/0.1)+x",
    "sin^(-1)(x)",
    "50%x",
    "90deg",
    "pi x",
    "binom(5,2)x",
    "-x^2",
    "x^17",
    "x^(-20)",
];

/// Points on both sides of 0 and of 1, and the ends of the line.
const POINTS: &[f64] = &[
    -8.0,
    -2.5,
    -1.0,
    -0.5,
    -0.1,
    0.0,
    1e-9,
    0.1,
    0.3,
    0.5,
    0.9,
    1.0,
    1.7,
    2.0,
    3.0,
    8.0,
    29.5,
    1e6,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
];

#[test]
fn every_function_compiles() {
    assert_eq!(CALLS.len(), 47);
    for text in CALLS {
        let f = compile(text, Rules::AS_WRITTEN);
        let values = POINTS
            .iter()
            .filter(|&&x| f.eval(&[x], &mut Scratch::default()).val.is_finite());
        assert!(values.count() > 1, "{text} has no values");
    }
}

/// One meaning: the value at a point does not depend on how it is asked for.
#[test]
fn every_way_to_ask_gives_the_same_bits() {
    let xs: Vec<f64> = (0..200).map(|i| f64::from(i) * 0.13 - 11.0).collect();
    let xs = [POINTS, &xs].concat();
    for rules in [Rules::AS_WRITTEN, Rules::default()] {
        for text in CALLS.iter().chain(FORMULAS) {
            let f = compile(text, rules);
            let mut scratch = Scratch::default();
            let mut out = vec![0.0; xs.len()];
            f.eval_many(&[0.0], 0, &xs, &mut out, &mut scratch);
            for (&x, many) in xs.iter().zip(out) {
                let one = f.eval(&[x], &mut scratch).val;
                for other in [many, f.value(&[x], &mut scratch)] {
                    assert!(
                        one.to_bits() == other.to_bits() || one.is_nan() && other.is_nan(),
                        "{text} at {x}: {one} and {other}"
                    );
                }
            }
        }
    }
}

/// By the default rules a formula is what the rest of the crate says it is, but
/// where that overflows, and where it is not taken as written.
#[test]
fn the_default_rules_are_the_librarys() {
    let mut differ = Vec::new();
    for text in CALLS.iter().chain(FORMULAS) {
        // Notation the other evaluator has no value for, or reads otherwise.
        if ["clamp", "%", "deg", "binom"]
            .iter()
            .any(|t| text.contains(t))
        {
            continue;
        }
        let e = parse(text);
        let f = compile(text, Rules::default());
        for &x in POINTS.iter().filter(|x| x.is_finite()) {
            let old = evaluate_fast_f64(&e, &HashMap::from([("x".to_string(), x)]));
            let old = match old {
                Some(z) if z.im.abs() <= 1e-12 * z.re.abs().max(1.0) => z.re,
                _ => f64::NAN,
            };
            let new = f.eval(&[x], &mut Scratch::default()).val;
            if !((old - new).abs() <= 1e-9 * old.abs().max(1.0) || old.is_nan() && new.is_nan()) {
                differ.push(format!("{text} at {x}: {old}, {new}"));
            }
        }
    }
    assert_eq!(
        differ,
        [
            // A step to infinity and back.
            "acot(x) at 0: NaN, 1.5707963267948966",
            // Complex exponentials, each too large.
            "tanh(x) at 1000000: NaN, 1",
            "sech(x) at 1000000: NaN, 0",
            "csch(x) at 1000000: NaN, 0",
            "coth(x) at 1000000: NaN, 1",
            // `0^0`.
            "x^x at 0: 1, NaN",
            // It is first made `floor(10x)+x`.
            "floor(x/0.1)+x at 0.3: 3.3, 2.3",
        ]
    );
}

/// The bound holds: the certified digits are within it.
#[test]
fn the_error_is_within_its_bound() {
    for text in [
        "3x^2-2x+1",
        "x^5-x^3/7+2.5",
        "sin(x)^2+cos(x)^2",
        "e^(-x^2)",
        "sqrt(x)-x",
        "x^0.3",
        "1/(1+x^2)",
        "log(x)/x",
        "tan(x)",
        "x^(-3)",
        "x^17",
        "atan(x)-x",
        "sinh(x)",
        "x^(2/3)",
    ] {
        let f = compile(text, Rules::AS_WRITTEN);
        // Floats that are not the decimals they come nearest to.
        for (p, q) in [(1, 10), (3, 10), (7, 10), (17, 10), (29, 10), (123, 10)] {
            let got = f.eval(&[p as f64 / q as f64], &mut Scratch::default());
            let e = substitute(
                &parse(text),
                &HashMap::from([("x".to_string(), Expr::Num(Number::rat(p, q)))]),
            );
            // The nearest float to the value is off by half a unit itself.
            let exact = evaluate_to_precision(&e, 25).to_f64().expect(text);
            let off = (got.val - exact).abs();
            assert!(
                off <= got.err + exact.abs() * f64::EPSILON / 2.0,
                "{text} at {p}/{q}: off by {off:e}, bound {:e}",
                got.err
            );
            assert!(
                got.err <= 1e-13 * exact.abs().max(1.0),
                "{text}: {:e}",
                got.err
            );
        }
    }
}

#[test]
fn rules_are_chosen_one_by_one() {
    let value = |text: &str, x: f64, rules: Rules| {
        compile(text, rules).eval(&[x], &mut Scratch::default()).val
    };
    let none = Rules::default();
    assert_eq!(value("abs(sqrt(x))", -4.0, none), 2.0);
    let rules = Rules {
        real_steps: true,
        ..none
    };
    assert!(value("abs(sqrt(x))", -4.0, rules).is_nan());

    assert!(value("(-8)^x", 1.0 / 3.0, none).is_nan());
    let rules = Rules {
        near_odd_roots: true,
        ..none
    };
    assert_eq!(value("(-8)^x", 1.0 / 3.0, rules), -2.0);

    assert_eq!(value("floor(100x)", 0.29, none), 28.0);
    let rules = Rules {
        exact_decimals: true,
        ..none
    };
    assert_eq!(value("floor(100x)", 0.29, rules), 29.0);

    assert!(value("1/x", 0.0, none).is_nan());
    let rules = Rules {
        infinite_poles: true,
        ..none
    };
    assert_eq!(value("1/x", 0.0, rules), f64::INFINITY);

    let e = Expr::sym("E");
    let capital = |rules| {
        let f = Formula::compile(&e, &[], rules).unwrap();
        f.constant().unwrap().val
    };
    assert_eq!(capital(none), std::f64::consts::E);
    assert!(capital(Rules {
        capital_e_is_a_letter: true,
        ..none
    })
    .is_nan());
}

/// A missing input makes a formula that reads it missing, whatever it does with
/// it, and is not what no value is.
#[test]
fn a_missing_input_is_not_no_value() {
    const MARK: u64 = 0x7ff8_0000_0000_0123;
    let missing = f64::from_bits(MARK);
    let rules = Rules {
        missing: Some(Missing {
            is: |x| x.to_bits() == MARK,
            value: missing,
        }),
        ..Rules::AS_WRITTEN
    };
    let f = Formula::compile(&parse("x^0+y"), &["x", "y", "z"], rules).unwrap();
    let mut scratch = Scratch::default();
    let mut bits = |at: [f64; 3]| {
        let value = f.value(&at, &mut scratch).to_bits();
        assert_eq!(value, f.eval(&at, &mut scratch).val.to_bits(), "{at:?}");
        value
    };
    assert_eq!(bits([missing, 1.0, 1.0]), MARK);
    assert_eq!(bits([f64::NAN, missing, 1.0]), MARK);
    assert_ne!(bits([f64::NAN, 1.0, 1.0]), MARK);
    assert_eq!(bits([2.0, 1.0, missing]), 2f64.to_bits());

    let mut out = [0.0; 3];
    f.eval_many(
        &[0.0, 1.0, missing],
        0,
        &[2.0, missing, f64::NAN],
        &mut out,
        &mut scratch,
    );
    assert_eq!(out[0], 2.0);
    assert_eq!(out[1].to_bits(), MARK);
    assert!(out[2].is_nan() && out[2].to_bits() != MARK);
    f.eval_many(&[0.0, missing, 1.0], 0, &[2.0], &mut out[..1], &mut scratch);
    assert_eq!(out[0].to_bits(), MARK);
}

#[test]
fn a_formula_has_several_inputs_in_the_order_named() {
    let e = parse("sqrt((a-b)^2+c)");
    let f = Formula::compile(&e, &["c", "b", "a"], Rules::AS_WRITTEN).unwrap();
    let mut scratch = Scratch::default();
    assert_eq!(f.eval(&[9.0, 1.0, 5.0], &mut scratch).val, 5.0);
    let mut out = [0.0; 2];
    f.eval_many(&[9.0, 1.0, 0.0], 2, &[5.0, 1.0], &mut out, &mut scratch);
    assert_eq!(out, [5.0, 3.0]);
    // An input's name is the input's, `e` and `i` too.
    let f = Formula::compile(&parse("e^2+i"), &["e", "i"], Rules::AS_WRITTEN).unwrap();
    assert_eq!(f.eval(&[3.0, 1.0], &mut scratch).val, 10.0);
}

#[test]
fn what_stands_for_no_number_is_refused() {
    let why = |text| Formula::compile(&parse(text), &["x"], Rules::AS_WRITTEN).err();
    assert_eq!(why("x+_"), Some(NotAFormula::Blank));
    assert_eq!(why("(x,1)"), Some(NotAFormula::NotANumber));
    assert_eq!(why("x<1"), Some(NotAFormula::NotANumber));
    assert_eq!(why("f(x)"), Some(NotAFormula::UnknownFunction));
    // A letter that is no input is a number nobody gave.
    assert!(at("x+y", 1.0).is_nan());
}

/// A closed formula, or a closed part of one, is worked out once.
#[test]
fn constants_are_folded() {
    let f = compile("2sin(pi/6)+1/4", Rules::AS_WRITTEN);
    let v = f.constant().unwrap();
    assert!((v.val - 1.25).abs() <= v.err, "{v:?}");
    // Not a step without a real value, where the formula is of complex ones.
    assert_eq!(at("sqrt(-4)*i*x", 1.0), -2.0);
}

/// Where a function jumps, a number roundoff leaves beside the jump is on it,
/// and one beyond roundoff is not.
#[test]
fn a_jump_allows_for_roundoff_and_no_more() {
    assert_eq!(at("floor(x)", 3.0 - 1e-12), 2.0);
    assert_eq!(at("floor((0.1+0.2)x)", 10.0), 3.0);
    assert_eq!(at("sign(0.1+0.2-0.3)", 0.0), 0.0);
    assert_eq!(at("sign(x)", 1e-300), 1.0);
    assert_eq!(at("mod(x,1)", 3.0 - 1e-12), 3.0 - 1e-12 - 2.0);
    assert_eq!(at("mod(x,-3)", 5.0), -1.0);
    assert_eq!(at("mod(x,0)", 5.0), 5.0);
    assert_eq!(at("round(x)", -2.5), -3.0);
    assert_eq!(at("round(x,2)", 1.005), 1.01);
    assert_eq!(at("round(x,-1)", 125.0), 130.0);
    // No bound worth the name: as the number stands.
    assert_eq!(at("floor(10^17 (x-1.0000001))", 1.0000001), 0.0);
}

#[test]
fn an_infinity_has_a_side() {
    let inf = f64::INFINITY;
    for (text, up, down) in [
        ("sign(x)", 1.0, -1.0),
        ("im(x)", 0.0, 0.0),
        ("re(x)", inf, -inf),
        ("floor(x)", inf, -inf),
        ("round(x)", inf, -inf),
        ("arg(x)", 0.0, std::f64::consts::PI),
    ] {
        assert_eq!((at(text, inf), at(text, -inf)), (up, down), "{text}");
        assert!(at(text, f64::NAN).is_nan(), "{text}");
    }
    assert!(at("mod(x,5)", inf).is_nan() && at("mod(x,5)", -inf).is_nan());
}

/// Arithmetic on numbers as typed is done on them, not on the floats nearest
/// them: a count that lands on a whole number is one.
#[test]
fn numbers_as_typed_are_added_and_divided_exactly() {
    let worth = |text: &str, rules: Rules| {
        let e = TextToAst::new(Default::default()).convert(text).unwrap();
        let f = Formula::compile(&e, &[], rules).unwrap();
        f.eval(&[], &mut Scratch::default()).val
    };
    for (text, exactly) in [
        ("(1000.3-1000)/0.1+1", 4.0),
        ("(0.1+0.7)*10", 8.0),
        ("0.1+0.2-0.3", 0.0),
        ("1/49*49", 1.0),
        ("1.1^2-1.21", 0.0),
        ("10.5^200-10.5^200", 0.0),
    ] {
        assert_eq!(worth(text, Rules::AS_WRITTEN), exactly, "{text}");
    }
    assert!(worth("0.5^0/0", Rules::AS_WRITTEN).is_infinite());
    assert!(worth("(0.5-0.5)^0", Rules::AS_WRITTEN).is_nan());
    assert!(worth("(1000.3-1000)/0.1+1", Rules::default()) < 4.0);
}

/// A zero typed with a sign keeps it, though as an exact number it has none.
#[test]
fn a_zero_keeps_the_sign_it_is_typed_with() {
    for text in ["1/(-0)", "-1/0", "1/(0*(-1))"] {
        assert_eq!(at(text, 0.0), f64::NEG_INFINITY, "{text}");
    }
    assert_eq!(at("-1/(-0)", 0.0), f64::INFINITY);
    assert_eq!(at("1/(0.1+0.2-0.3)", 0.0), f64::INFINITY);
    assert_eq!(at("atan2(-0,-1)", 0.0), -std::f64::consts::PI);
}

/// The index `1/k` is the power `k`, of a negative number too; an infinite index
/// or modulus gives no value, nor does an index of 0.
#[test]
fn roots_of_a_fractional_index_are_powers() {
    for (text, x, is) in [
        ("nthroot(x,1/3)", -8.0, -512.0),
        ("nthroot(x,0.2)", -2.0, -32.0),
        ("nthroot(x,0.1)", -1.0, 1.0),
        ("nthroot(x,0.5)", 3.0, 9.0),
        ("nthroot(x,3)", -8.0, -2.0),
    ] {
        assert!((at(text, x) - is).abs() <= 1e-12 * f64::abs(is), "{text}");
    }
    for text in [
        "nthroot(x,0.3)",
        "nthroot(x,2)",
        "nthroot(x,0)",
        "nthroot(x,1/0)",
    ] {
        assert!(at(text, -8.0).is_nan(), "{text}");
    }
    assert!(at("mod(x,1/0)", 3.0).is_nan() && at("nthroot(x,1/0)", 3.0).is_nan());
    assert!(at("nthroot(x,0)", 5.0).is_nan() && at("nthroot(1,x)", f64::NAN).is_nan());
}

/// One operation on two inputs, worked out alone, gives the bits the formula
/// gives.
#[test]
fn an_operation_on_two_inputs_is_known_as_one() {
    let of = |text: &str| {
        let e = TextToAst::new(Default::default()).convert(text).unwrap();
        Formula::compile(&e, &["x", "y"], Rules::AS_WRITTEN).unwrap()
    };
    let values = [
        0.0,
        -0.0,
        0.1,
        -3.0,
        1e300,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for text in ["x+y", "x-y", "y-x", "x*y", "x/y", "x+x"] {
        let f = of(text);
        let one = f.of_two().expect(text);
        for (a, b) in values.iter().flat_map(|a| values.map(|b| (*a, b))) {
            let at = [a, b];
            let [i, j] = one.inputs.map(|i| at[i as usize]);
            let (is, got) = (f.eval(&at, &mut Scratch::default()).val, one.of(i, j));
            assert!(
                is.to_bits() == got.to_bits() || is.is_nan() && got.is_nan(),
                "{text} at {at:?}: {got}, not {is}"
            );
        }
    }
    for text in ["x+y+1", "x^y", "x", "sin(x)", "x*y*i"] {
        assert!(of(text).of_two().is_none(), "{text}");
    }
}
