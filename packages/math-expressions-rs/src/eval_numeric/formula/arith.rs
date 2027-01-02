//! Arithmetic on values and on values with error bounds.

use super::super::certified_digits::float_bounds::{Approx64, U};

/// No value.
pub(super) const NONE: Approx64 = Approx64 {
    val: f64::NAN,
    err: f64::INFINITY,
};

/// An error `e` scaled by `d`: none of no error, however steep `d`.
#[inline]
pub(super) fn scaled(d: f64, e: f64) -> f64 {
    if e == 0.0 {
        0.0
    } else {
        d.abs() * e
    }
}

#[inline]
pub(super) fn add(a: Approx64, b: Approx64) -> Approx64 {
    let val = a.val + b.val;
    Approx64 {
        val,
        err: a.err + b.err + val.abs() * U,
    }
}

#[inline]
pub(super) fn mul(a: Approx64, b: Approx64) -> Approx64 {
    let val = a.val * b.val;
    Approx64 {
        val,
        err: a.val.abs() * b.err + b.val.abs() * a.err + a.err * b.err + val.abs() * U,
    }
}

#[inline]
pub(super) fn div(a: Approx64, b: Approx64) -> Approx64 {
    let val = a.val / b.val;
    let least = b.val.abs() - b.err;
    let err = if least > 0.0 {
        (a.err + scaled(val, b.err)) / least + val.abs() * U
    } else {
        f64::INFINITY
    };
    Approx64 { val, err }
}

/// `a^k` for a whole `k`.
///
/// Up to the 16th it is by multiplication in twice the precision, which is as
/// good as [`libm::pow`] and much faster.
#[inline]
pub(super) fn pow_int(a: f64, k: i32) -> f64 {
    match k {
        1 => a,
        2 => a * a,
        -1 => 1.0 / a,
        3..=16 => {
            let (mut h, mut l) = (a, 0.0);
            for bit in (0..31 - k.leading_zeros()).rev() {
                (h, l) = times((h, l), (h, l));
                if k >> bit & 1 == 1 {
                    (h, l) = times((h, l), (a, 0.0));
                }
            }
            // Past the range where the low half is exact.
            if h.is_finite() && h.abs() > 1e-280 {
                h
            } else {
                libm::pow(a, f64::from(k))
            }
        }
        _ => libm::pow(a, f64::from(k)),
    }
}

/// The product of two numbers held as a sum of two floats.
#[inline]
fn times((ah, al): (f64, f64), (bh, bl): (f64, f64)) -> (f64, f64) {
    /// `x` in two halves of 26 bits.
    #[inline]
    fn split(x: f64) -> (f64, f64) {
        let c = 134_217_729.0 * x;
        let h = c - (c - x);
        (h, x - h)
    }
    let p = ah * bh;
    let ((a1, a2), (b1, b2)) = (split(ah), split(bh));
    let e = ((a1 * b1 - p) + a1 * b2 + a2 * b1) + a2 * b2;
    let e = e + (ah * bl + al * bh);
    let h = p + e;
    (h, e - (h - p))
}

/// Whether the numerator is odd of the fraction with an odd denominator that
/// `b`, not whole, agrees with to about 12 digits.
fn near_odd_root(b: f64) -> Option<bool> {
    /// The largest denominator looked for: past it, a decimal written for its
    /// own sake would be taken for a fraction by chance.
    const MOST: f64 = 999.0;
    // The fractions nearest `b` for their size are its continued fraction's.
    let (mut x, mut h, mut k) = (b, (1.0, 0.0), (0.0, 1.0));
    for _ in 0..20 {
        let a = x.floor();
        h = (a * h.0 + h.1, h.0);
        k = (a * k.0 + k.1, k.0);
        if k.0 > MOST {
            return None;
        }
        if (b * k.0 - h.0).abs() < f64::max(1e-12, 4.0 * f64::EPSILON * h.0.abs()) {
            return (k.0 % 2.0 != 0.0).then_some(h.0 % 2.0 != 0.0);
        }
        x = 1.0 / (x - a);
    }
    None
}

/// How powers are taken.
#[derive(Debug, Clone, Copy)]
pub(super) struct Powers {
    /// `0^0`, `∞^0` and `1^∞` have no value.
    pub strict: bool,
    /// [`Rules::near_odd_roots`](super::Rules::near_odd_roots).
    pub near: bool,
}

/// `a^b`, by the real root of a negative `a` where `b` is a fraction with an
/// odd denominator: `written`, whether its numerator is odd, where the formula
/// says so itself.
#[inline]
pub(super) fn pow(a: f64, b: f64, written: Option<bool>, by: Powers) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if b.fract() == 0.0 && b.abs() <= 16.0 {
        if b != 0.0 {
            return pow_int(a, b as i32);
        }
        return match by.strict && (a == 0.0 || a.is_infinite()) {
            true => f64::NAN,
            false => 1.0,
        };
    }
    if by.strict && a.abs() == 1.0 && b.is_infinite() {
        return f64::NAN;
    }
    if a < 0.0 && b.fract() != 0.0 {
        let odd = written.or_else(|| by.near.then(|| near_odd_root(b)).flatten());
        return match odd {
            Some(odd) => {
                let root = libm::pow(-a, b);
                match odd {
                    true => -root,
                    false => root,
                }
            }
            None => f64::NAN,
        };
    }
    libm::pow(a, b)
}

/// The bound on the error of `val`, the power `a^b`.
#[inline]
pub(super) fn pow_err(a: Approx64, b: Approx64, val: f64) -> f64 {
    let of_base = scaled(b.val * (val / a.val), a.err);
    let of_exponent = if b.err == 0.0 {
        0.0
    } else {
        scaled(val * libm::log(a.val.abs()), b.err)
    };
    of_base + of_exponent + val.abs() * 2.0 * U
}

/// The logarithm of `x` in base `b`: a whole number where `x` is a power of `b`.
#[inline]
pub(super) fn log_base(x: f64, b: f64) -> f64 {
    let v = ln(x) / ln(b);
    let whole = v.round();
    if (v - whole).abs() <= 1e-12 * v.abs() && libm::pow(b, whole) == x {
        whole
    } else {
        v
    }
}

/// The natural logarithm, with no value at 0.
#[inline]
pub(super) fn ln(x: f64) -> f64 {
    if x == 0.0 {
        f64::NAN
    } else {
        libm::log(x)
    }
}
