//! The functions of real numbers a formula calls, the
//! [`FnDef::real`](crate::special_functions::FnDef) of each.

use super::super::certified_digits::float_bounds::{Approx64, U};
use super::arith::{ln as ln_of, scaled, NONE};
use crate::special_functions as defs;
use num_complex::Complex64;

/// How a function of real numbers is computed, and how far its value is off.
///
/// A function without one has the value its complex rule gives
/// (`FnDef::eval1` and the like), with no bound on the error.
pub enum RealFn {
    /// Of one argument, off by at most `ulps` units of roundoff.
    One {
        f: fn(f64) -> f64,
        /// How steep it is, for what its argument is off by.
        df: fn(f64) -> f64,
        ulps: f64,
    },
    /// Of the last argument and what the ones before gave, one at a time; no
    /// steeper than 1.
    Fold(fn(f64, f64) -> f64),
    /// Of from `least` to `most` arguments with their error bounds.
    Of {
        f: fn(&[Approx64], Exact) -> Approx64,
        least: usize,
        most: usize,
        /// Whether its value depends on the bounds, as it does where it jumps.
        jumps: bool,
    },
}

/// Whether decimals are exact
/// ([`Rules::exact_decimals`](super::Rules::exact_decimals)).
pub type Exact = bool;

const fn one(f: fn(f64) -> f64, df: fn(f64) -> f64) -> RealFn {
    RealFn::One { f, df, ulps: 2.0 }
}

const fn jump(f: fn(&[Approx64], Exact) -> Approx64, least: usize, most: usize) -> RealFn {
    RealFn::Of {
        f,
        least,
        most,
        jumps: true,
    }
}

/// As far as `x` may be from a number and still be it, where a function jumps:
/// its error, if that is known to be small, or a few units in its last place.
fn slack(x: Approx64, exact: Exact) -> f64 {
    if !exact {
        return 0.0;
    }
    let size = x.val.abs();
    let ulps = 1e-15 * size;
    if x.err <= 1e-9 * size.max(1.0) {
        ulps.max(x.err)
    } else {
        ulps
    }
}

/// `x` rounded by `f`, or the whole number it is but for roundoff.
fn whole(x: Approx64, exact: Exact, f: fn(f64) -> f64) -> f64 {
    let near = x.val.round();
    if (x.val - near).abs() <= slack(x, exact) {
        near
    } else {
        f(x.val)
    }
}

/// A value a jump gives: with no error, on its side of the jump.
fn settled(val: f64) -> Approx64 {
    if val.is_nan() {
        NONE
    } else {
        Approx64 { val, err: 0.0 }
    }
}

/// `x` to the nearest whole number, halves away from 0.
fn round_half_away(x: Approx64, exact: Exact) -> f64 {
    let size = x.val.abs();
    let half = size.floor() + 0.5;
    let up = size >= half || half - size <= slack(x, exact);
    (size.floor() + f64::from(u8::from(up))).copysign(x.val)
}

fn round(xs: &[Approx64], exact: Exact) -> Approx64 {
    let x = xs[0];
    if !x.val.is_finite() {
        return settled(x.val);
    }
    let Some(places) = xs.get(1) else {
        return settled(round_half_away(x, exact));
    };
    let places = places.val.round();
    if places.is_nan() {
        return NONE;
    }
    // Past what a float holds, there is nothing to round.
    let scale = libm::pow(10.0, places.abs());
    let by = Approx64 {
        val: scale,
        err: 0.0,
    };
    let scaled = if places >= 0.0 {
        super::arith::mul(x, by)
    } else {
        super::arith::div(x, by)
    };
    if !scaled.val.is_finite() || (places > 0.0 && scaled.val.abs() >= 1e16) {
        return x;
    }
    let near = round_half_away(scaled, exact);
    let val = if places >= 0.0 {
        near / scale
    } else {
        near * scale
    };
    Approx64 {
        val,
        err: val.abs() * U,
    }
}

/// `a - b floor(a/b)`, which has the sign of `b`, and `a` where `b` is 0. None
/// where `b` is infinite.
fn modulo(xs: &[Approx64], exact: Exact) -> Approx64 {
    let [a, b] = [xs[0], xs[1]];
    if b.val == 0.0 {
        return a;
    }
    if b.val.is_infinite() {
        return NONE;
    }
    let q = super::arith::div(a, b);
    let near = q.val.round();
    if exact && (q.val - near).abs() <= slack(q, exact) {
        return settled(0.0);
    }
    let n = q.val.floor();
    let val = a.val - b.val * n;
    Approx64 {
        val,
        err: a.err + scaled(n, b.err) + (val.abs() + (b.val * n).abs()) * U,
    }
}

fn sign(xs: &[Approx64], exact: Exact) -> Approx64 {
    let x = xs[0];
    settled(if x.val.is_nan() {
        f64::NAN
    } else if x.val == 0.0 || (x.val.is_finite() && x.val.abs() <= slack(x, exact)) {
        0.0
    } else {
        x.val.signum()
    })
}

fn clamp(xs: &[Approx64], _: Exact) -> Approx64 {
    let [x, lo, hi] = [xs[0], xs[1], xs[2]];
    // No value between bounds that leave no room, or from one that is none.
    if x.val.is_nan() || lo.val.is_nan() || hi.val.is_nan() || lo.val > hi.val {
        NONE
    } else if x.val < lo.val {
        lo
    } else if x.val > hi.val {
        hi
    } else {
        x
    }
}

fn atan2(xs: &[Approx64], _: Exact) -> Approx64 {
    let [y, x] = [xs[0], xs[1]];
    let val = libm::atan2(y.val, x.val);
    let square = y.val * y.val + x.val * x.val;
    Approx64 {
        val,
        err: scaled(x.val / square, y.err) + scaled(y.val / square, x.err) + val.abs() * 2.0 * U,
    }
}

/// The value of a function of two whole numbers by its complex rule, which is
/// off by a few units for each factor it multiplies.
fn counts(f: fn(Complex64, Complex64) -> Option<Complex64>, xs: &[Approx64]) -> Approx64 {
    let z = f(
        Complex64::new(xs[0].val, 0.0),
        Complex64::new(xs[1].val, 0.0),
    );
    match z {
        Some(z) => Approx64 {
            val: z.re,
            err: z.re.abs() * U * 4.0 * xs[1].val.abs(),
        },
        None => NONE,
    }
}

fn nthroot(xs: &[Approx64], _: Exact) -> Approx64 {
    let [a, n] = [xs[0], xs[1]];
    if !n.val.is_finite() || n.val == 0.0 {
        return NONE;
    }
    let odd = n.val.fract() == 0.0 && n.val % 2.0 != 0.0;
    if a.val < 0.0 && !odd {
        // The index `1/3` is the power 3.
        let power = (1.0 / n.val).round();
        let whole = (power * n.val - 1.0).abs() <= 1e-12;
        if n.val.fract() == 0.0 || !whole {
            return NONE;
        }
        let val = libm::pow(a.val, power);
        return Approx64 {
            val,
            err: super::arith::pow_err(a, settled(power), val),
        };
    }
    let mut root = match n.val {
        2.0 => a.val.sqrt(),
        3.0 => libm::cbrt(a.val),
        _ => libm::pow(a.val.abs(), 1.0 / n.val).copysign(if odd { a.val } else { 1.0 }),
    };
    let near = root.round();
    if (root - near).abs() <= 1e-14 * near.abs() && libm::pow(near, n.val) == a.val {
        root = near;
    }
    let inverse = super::arith::div(settled(1.0), n);
    Approx64 {
        val: root,
        err: super::arith::pow_err(a, inverse, root),
    }
}

/// `x!`, which is `Γ(x + 1)`; of a whole number, the product.
fn factorial(x: f64) -> f64 {
    if (0.0..=170.0).contains(&x) && x.fract() == 0.0 {
        return (2..=x as u32).fold(1.0, |f, k| f * f64::from(k));
    }
    let z = defs::misc::FACTORIAL.eval1.expect("defined")(Complex64::new(x, 0.0));
    z.map_or(f64::NAN, |z| z.re)
}

fn log10(x: f64) -> f64 {
    if x == 0.0 {
        f64::NAN
    } else {
        libm::log10(x)
    }
}

fn log2(x: f64) -> f64 {
    if x == 0.0 {
        f64::NAN
    } else {
        libm::log2(x)
    }
}

fn erf(x: f64) -> f64 {
    defs::misc::erf_real(x)
}

fn erf_slope(x: f64) -> f64 {
    std::f64::consts::FRAC_2_SQRT_PI * libm::exp(-x * x)
}

/// The steepness of a function that is off by no more than its argument.
fn flat(_: f64) -> f64 {
    1.0
}

fn unknown(_: f64) -> f64 {
    f64::INFINITY
}

/// 0, of an infinity too; none of no value.
fn zero(x: f64) -> f64 {
    if x.is_nan() {
        x
    } else {
        0.0
    }
}

fn square(x: f64) -> f64 {
    x * x
}

pub(crate) const SIN: RealFn = one(libm::sin, libm::cos);
pub(crate) const COS: RealFn = one(libm::cos, libm::sin);
pub(crate) const TAN: RealFn = one(libm::tan, |x| 1.0 / square(libm::cos(x)));
pub(crate) const SEC: RealFn = one(
    |x| 1.0 / libm::cos(x),
    |x| libm::sin(x) / square(libm::cos(x)),
);
pub(crate) const CSC: RealFn = one(
    |x| 1.0 / libm::sin(x),
    |x| libm::cos(x) / square(libm::sin(x)),
);
pub(crate) const COT: RealFn = one(|x| 1.0 / libm::tan(x), |x| 1.0 / square(libm::sin(x)));
pub(crate) const ASIN: RealFn = one(libm::asin, |x| 1.0 / (1.0 - x * x).sqrt());
pub(crate) const ACOS: RealFn = one(libm::acos, |x| 1.0 / (1.0 - x * x).sqrt());
pub(crate) const ATAN: RealFn = one(libm::atan, |x| 1.0 / (1.0 + x * x));
pub(crate) const ASEC: RealFn = one(
    |x| libm::acos(1.0 / x),
    |x| 1.0 / (x * (x * x - 1.0).sqrt()),
);
pub(crate) const ACSC: RealFn = one(
    |x| libm::asin(1.0 / x),
    |x| 1.0 / (x * (x * x - 1.0).sqrt()),
);
pub(crate) const ACOT: RealFn = one(|x| libm::atan(1.0 / x), |x| 1.0 / (1.0 + x * x));
pub(crate) const ATAN2: RealFn = RealFn::Of {
    f: atan2,
    least: 2,
    most: 2,
    jumps: false,
};
pub(crate) const SINH: RealFn = one(libm::sinh, libm::cosh);
pub(crate) const COSH: RealFn = one(libm::cosh, libm::sinh);
pub(crate) const TANH: RealFn = one(libm::tanh, flat);
pub(crate) const SECH: RealFn = one(|x| 1.0 / libm::cosh(x), flat);
pub(crate) const CSCH: RealFn = one(
    |x| 1.0 / libm::sinh(x),
    |x| libm::cosh(x) / square(libm::sinh(x)),
);
pub(crate) const COTH: RealFn = one(|x| 1.0 / libm::tanh(x), |x| 1.0 / square(libm::sinh(x)));
pub(crate) const ASINH: RealFn = one(libm::asinh, flat);
pub(crate) const ACOSH: RealFn = one(libm::acosh, |x| 1.0 / (x * x - 1.0).sqrt());
pub(crate) const ATANH: RealFn = one(libm::atanh, |x| 1.0 / (1.0 - x * x));
pub(crate) const ASECH: RealFn = one(
    |x| libm::acosh(1.0 / x),
    |x| 1.0 / (x * (1.0 - x * x).sqrt()),
);
pub(crate) const ACSCH: RealFn = one(
    |x| libm::asinh(1.0 / x),
    |x| 1.0 / (x * (x * x + 1.0).sqrt()),
);
pub(crate) const ACOTH: RealFn = one(|x| libm::atanh(1.0 / x), |x| 1.0 / (1.0 - x * x));
pub(crate) const EXP: RealFn = one(libm::exp, libm::exp);
pub(crate) const LOG: RealFn = one(ln_of, |x| 1.0 / x);
pub(crate) const LOG10: RealFn = one(log10, |x| 1.0 / (x * std::f64::consts::LN_10));
pub(crate) const LOG2: RealFn = one(log2, |x| 1.0 / (x * std::f64::consts::LN_2));
pub(crate) const SQRT: RealFn = RealFn::One {
    f: f64::sqrt,
    df: |x| 0.5 / x.sqrt(),
    ulps: 1.0,
};
pub(crate) const CBRT: RealFn = one(libm::cbrt, |x| 1.0 / (3.0 * square(libm::cbrt(x))));
pub(crate) const NTHROOT: RealFn = RealFn::Of {
    f: nthroot,
    least: 2,
    most: 2,
    jumps: false,
};
pub(crate) const ABS: RealFn = RealFn::One {
    f: f64::abs,
    df: flat,
    ulps: 0.0,
};
pub(crate) const SIGN: RealFn = jump(sign, 1, 1);
pub(crate) const MOD: RealFn = jump(modulo, 2, 2);
pub(crate) const FLOOR: RealFn = jump(|xs, e| settled(whole(xs[0], e, f64::floor)), 1, 1);
pub(crate) const CEIL: RealFn = jump(|xs, e| settled(whole(xs[0], e, f64::ceil)), 1, 1);
pub(crate) const ROUND: RealFn = jump(round, 1, 2);
pub(crate) const CLAMP: RealFn = RealFn::Of {
    f: clamp,
    least: 3,
    most: 3,
    jumps: false,
};
pub(crate) const ERF: RealFn = one(erf, erf_slope);
/// `Γ` is good to about 13 digits.
pub(crate) const FACTORIAL: RealFn = RealFn::One {
    f: factorial,
    df: unknown,
    ulps: 1000.0,
};
pub(crate) const ARG: RealFn = one(
    |x| {
        if x < 0.0 {
            std::f64::consts::PI
        } else {
            zero(x)
        }
    },
    |_| 0.0,
);
/// `re` and `conj` of a real number.
pub(crate) const ITSELF: RealFn = RealFn::One {
    f: |x| x,
    df: flat,
    ulps: 0.0,
};
pub(crate) const IM: RealFn = RealFn::One {
    f: zero,
    df: |_| 0.0,
    ulps: 0.0,
};
pub(crate) const NPR: RealFn = RealFn::Of {
    f: |xs, _| counts(defs::misc::NPR.eval2.expect("defined"), xs),
    least: 2,
    most: 2,
    jumps: false,
};
pub(crate) const NCR: RealFn = RealFn::Of {
    f: |xs, _| counts(defs::misc::NCR.eval2.expect("defined"), xs),
    least: 2,
    most: 2,
    jumps: false,
};
/// The least and the greatest: none where any is none.
pub(crate) const MIN: RealFn = RealFn::Fold(|a, b| match a.is_nan() || b.is_nan() {
    true => f64::NAN,
    false => a.min(b),
});
pub(crate) const MAX: RealFn = RealFn::Fold(|a, b| match a.is_nan() || b.is_nan() {
    true => f64::NAN,
    false => a.max(b),
});
