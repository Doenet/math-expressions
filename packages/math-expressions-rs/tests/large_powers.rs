//! A power with a large result needs guard bits for its intermediate values in
//! proportion: a rounding error in one factor is multiplied by all the others.
//! Without them `pi^100` was certified as 5.18784812e49 for 5.18784831e49.
//!
//! Reference values are from mpmath, at 3000 bits.

use math_expressions::eval_numeric::certified_digits::{
    evaluate_to_precision, fix::MpFix, Precise,
};
use math_expressions::{evaluate_to_constant, Expr, TextToAst, TextToAstOptions};

fn parse(s: &str) -> Expr {
    TextToAst::new(TextToAstOptions::default())
        .convert(s)
        .unwrap_or_else(|e| panic!("parse {s:?}: {e}"))
}

fn assert_value(s: &str, re: f64, im: f64) {
    for digits in [16, 20, 50] {
        let p = evaluate_to_precision(&parse(s), digits);
        let (a, b) = p.to_complex_f64().unwrap_or_else(|| panic!("{s}: {p:?}"));
        let err = (a - re).hypot(b - im) / re.hypot(im);
        assert!(
            err < 1e-14,
            "{s} at {digits} digits: got {a:e} + {b:e} i, off by {err:e}"
        );
    }
    assert_digits_agree(s);
}

/// The size of (re, im) as a power of 2.
fn log2_size((re, im): &(MpFix, MpFix)) -> f64 {
    re.log2_abs().max(im.log2_abs())
}

/// The 100 digits delivered must be the first of 300: an `f64` reference
/// cannot tell too few guard bits from enough.
fn assert_digits_agree(s: &str) {
    let [a, b] = [100, 300].map(|digits| match evaluate_to_precision(&parse(s), digits) {
        Precise::Bounded(m) => (m, MpFix::zero(0)),
        Precise::Complex { re, im } => (re, im),
        other => panic!("{s} at {digits} digits: {other:?}"),
    });
    let minus = |x: &MpFix, y: &MpFix| {
        let scale = x.scale.min(y.scale);
        let mant = x.at_scale(scale).mant - y.at_scale(scale).mant;
        MpFix { mant, scale }
    };
    let off = log2_size(&(minus(&a.0, &b.0), minus(&a.1, &b.1))) - log2_size(&b);
    assert!(
        off < -99.0 * 10f64.log2(),
        "{s}: 100 digits are off by 2^{off:.0}"
    );
}

#[test]
fn integer_powers() {
    for (s, want) in [
        ("pi^30", 8.212_893_304_027_496e14),
        ("pi^100", 5.187_848_314_319_613e49),
        ("(-pi)^101", -1.629_810_615_220_469e50),
        ("sin(1/5)^(-60)", 1.294_643_713_003_028_5e42),
        ("sin(pi*10^(-20))^(-1)", 3.183_098_861_837_906_7e19),
    ] {
        assert_value(s, want, 0.0);
    }
}

#[test]
fn a_large_power_as_a_constant() {
    let v = evaluate_to_constant(&parse("pi^100")).unwrap();
    assert!(
        (v.re / 5.187_848_314_319_613e49 - 1.0).abs() < 1e-14,
        "{v:?}"
    );
}

#[test]
fn general_powers() {
    for (s, want) in [
        ("2^(100*pi)", 3.727_024_853_294_632e94),
        ("pi^(60*sqrt(2))", 1.529_556_590_960_591_8e42),
        ("sin(1/5)^(-60*pi)", 1.991_690_741_983_793_1e132),
        // Right before the planner found its operands, by a lucky surplus.
        ("cosh(pi)/cos(pi)/2^(-20*pi)", -9.515_444_481_676_29e19),
        // The exponent multiplies the error in the logarithm of the base by 10^16.
        (
            "(1+pi*10^(-15))^(10^16*sqrt(2))",
            1.973_310_550_283_523_7e19,
        ),
        // The base is so close to 1 that its logarithm is easily lost.
        (
            "(1+pi*10^(-16))^(10^17*sqrt(2))",
            1.973_310_550_283_647_7e19,
        ),
    ] {
        assert_value(s, want, 0.0);
    }
}

#[test]
fn complex_powers() {
    for (s, re, im) in [
        ("i*pi^100", 0.0, 5.187_848_314_319_613e49),
        (
            "(pi+i)^100",
            5.340_827_330_025_197e51,
            -3.646_173_447_594_118e51,
        ),
        (
            "(pi+i)^(100*sqrt(2))",
            1.720_095_462_057_238e73,
            -7.284_801_349_282_723e72,
        ),
        (
            "exp(100+i)",
            1.452_395_890_166_931e43,
            2.261_972_578_603_011_5e43,
        ),
        (
            "pi^(100+i)",
            2.144_096_807_839_242e49,
            4.724_046_889_162_133e49,
        ),
        // The fourth quadrant, for the sine and cosine.
        (
            "exp(100+5*i)",
            7.625_171_832_287_263e42,
            -2.577_700_780_425_586e43,
        ),
        (
            "exp(400+i)",
            2.821_172_113_400_167e173,
            4.393_715_241_990_416e173,
        ),
        // Neither part of the base exceeds 1, only its absolute value.
        (
            "(3/4+pi/4*i)^2000",
            -2.289_560_093_862_578e71,
            3.749_791_796_093_41e71,
        ),
        // The argument of the base alone makes these large, in each quadrant.
        (
            "(1+2*i)^(-60*sqrt(2)*i)",
            4.243_783_476_826_788e40,
            4.662_439_046_864_151e40,
        ),
        (
            "(-1+2*i)^(-60*sqrt(2)*i)",
            6.303_912_398_570_058e74,
            6.925_802_759_635_873e74,
        ),
        (
            "(1-2*i)^(60*sqrt(2)*i)",
            4.243_783_476_826_788e40,
            -4.662_439_046_864_151e40,
        ),
        (
            "(-1-2*i)^(60*sqrt(2)*i)",
            6.303_912_398_570_058e74,
            -6.925_802_759_635_873e74,
        ),
        // Of absolute value 1, whatever the size of the exponent.
        (
            "pi^(50000*i)",
            -0.983_435_978_802_600_6,
            0.181_255_829_138_185_1,
        ),
        // The same, with an exponent that multiplies the error in the logarithm.
        (
            "(3/5+4/5*i)^(10^40*sqrt(2))",
            0.950_492_357_140_846_3,
            0.310_747_934_855_306_5,
        ),
    ] {
        assert_value(s, re, im);
    }
}

#[test]
fn a_power_of_unknown_or_excessive_size_is_not_certified() {
    for s in [
        // e^(pi*sqrt(2)); the base rounds to 1 and the exponent exceeds f64.
        "(1+pi*10^(-400))^(10^400*sqrt(2))",
        // Refused at once, not after computing a logarithm to billions of bits.
        "2^(10^9*pi)",
        "(1+i)^(10^9*pi)",
    ] {
        let p = evaluate_to_precision(&parse(s), 20);
        assert!(matches!(p, Precise::Unknown(_)), "{s}: {p:?}");
    }
}
