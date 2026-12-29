//! An exponential far below the precision asked for must not be computed at a
//! scale coarser than its own constants. `1+exp(-560)` asked `ln 2` for a
//! positive scale, the shift amount wrapped to about 2^32, and the evaluation
//! never finished, holding about 2 GB of memory.

use math_expressions::eval_numeric::certified_digits::fix::MpFix;
use math_expressions::eval_numeric::certified_digits::kernels::{
    const_ln2, const_pi, exp_fix, Budget,
};
use math_expressions::{
    evaluate_to_constant, evaluate_to_precision, Expr, Precise, TextToAst, TextToAstOptions,
};

fn parse(s: &str) -> Expr {
    TextToAst::new(TextToAstOptions::default())
        .convert(s)
        .unwrap_or_else(|e| panic!("parse {s:?}: {e}"))
}

fn constant(s: &str) -> f64 {
    let v = evaluate_to_constant(&parse(s)).unwrap_or_else(|| panic!("{s} has no constant value"));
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
        // These two simplify to 1 before any kernel runs.
        ("exp(-560)*exp(560)", 1.0),
        ("(1+exp(-560)-1)*exp(560)", 1.0),
    ] {
        assert!((constant(s) - want).abs() <= 1e-13, "{s}: {}", constant(s));
    }
}

/// `m · 2^1000`, which keeps a value too small for `f64` readable as one.
fn scaled_up(m: MpFix) -> f64 {
    MpFix {
        scale: m.scale + 1000,
        mant: m.mant,
    }
    .to_f64()
}

/// The references are mpmath's, times 2^1000.
#[test]
fn certified_digits_of_tiny_values() {
    for (s, digits, re, im) in [
        // Zero at a coarse scale must refine, not come back as the answer.
        ("log(1-exp(-100))", 15, -3.98609342769318e257, 0.0),
        // Subnormal as an f64, the first one just barely.
        ("exp(-710)", 15, 4.796379219040232e-8, 0.0),
        ("exp(-720)", 15, 2.177552796586685e-12, 0.0),
        (
            "exp(-740+i)",
            15,
            2.425023081368504e-21,
            3.776749679389742e-21,
        ),
    ] {
        let got = match evaluate_to_precision(&parse(s), digits) {
            Precise::Bounded(m) => (scaled_up(m), 0.0),
            Precise::Complex { re, im } => (scaled_up(re), scaled_up(im)),
            other => panic!("{s}: {other:?}"),
        };
        for (got, want) in [(got.0, re), (got.1, im)] {
            assert!(
                (got - want).abs() <= want.abs() * 1e-14,
                "{s}: {got:e}, not {want:e}"
            );
        }
    }
}

/// Zero is only within one ulp where the scale is coarse enough, so walk the
/// scale across that point, on both signs of the argument.
#[test]
fn kernels_stay_within_one_ulp_at_coarse_scales() {
    // `fine` carries 80 bits more than any scale it is compared at.
    let assert_within_ulp = |what: &str, got: MpFix, s: i32, fine: &MpFix| {
        assert_eq!(got.scale, s, "{what} at {s}");
        let diff = &got.refine_exact(fine.scale).mant - &fine.mant;
        let ulp = MpFix::from_f64(1.0, 0).unwrap().mant << (s - fine.scale) as u32;
        assert!(diff <= ulp && -diff <= ulp, "{what} at {s}: {got:?}");
    };
    let exp = |v: f64, s: i32| {
        let mut budget = Budget { remaining: 100_000 };
        exp_fix(&MpFix::from_f64(v, -60).unwrap(), s, &mut budget).unwrap()
    };
    for v in [-560.0, -30.0, -0.5, 0.5, 30.0, 560.0] {
        let magnitude = (v / std::f64::consts::LN_2) as i32;
        let fine = exp(v, magnitude - 100);
        for s in (magnitude - 20)..(magnitude + 80) {
            // A fresh thread, so no finer cached constant hides a coarse request.
            let got = std::thread::spawn(move || exp(v, s)).join().unwrap();
            assert_within_ulp(&format!("exp({v})"), got, s, &fine);
        }
    }
    for (name, constant) in [("pi", const_pi as fn(i32) -> MpFix), ("ln2", const_ln2)] {
        let fine = constant(-100);
        for s in -20..80 {
            let got = std::thread::spawn(move || constant(s)).join().unwrap();
            assert_within_ulp(name, got, s, &fine);
        }
    }
}
