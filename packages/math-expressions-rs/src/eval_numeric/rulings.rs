//! What a formula is worth, as agreed cases: one table, run here and by the
//! programs that use this crate, so that two evaluators cannot come to differ
//! about it without a test failing.
//!
//! The rules the cases pin:
//!
//! 1. A formula is evaluated as written. If a step in it has no real value
//!    the whole has none, unless the formula itself contains `i`.
//! 2. Cancelling gives no value where the formula as written has none.
//! 3. A typed decimal is exactly that decimal, also where a function jumps.
//! 4. A negative number has its real root for an exponent that is a fraction
//!    with an odd denominator, or a decimal that agrees with one to about 12
//!    digits.
//! 5. `1/0` is infinite, and the logarithm of 0 is minus infinity; what is
//!    worked out from either follows from it.

/// What a formula is worth at a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Worth {
    /// Exactly this number. An infinity is one.
    Exactly(f64),
    /// This number to within a few units in the last place: the last digit
    /// depends on which math library computed it.
    Nearly(f64),
    /// No value.
    None,
}

impl Worth {
    /// Whether `got` (`NaN` for no value) is this.
    pub fn is(self, got: f64) -> bool {
        match self {
            Worth::Exactly(v) => got == v,
            Worth::Nearly(v) => (got - v).abs() <= 4.0 * f64::EPSILON * v.abs(),
            Worth::None => got.is_nan(),
        }
    }
}

/// One agreed case: `formula`, in text syntax, with `x` at `at`.
#[derive(Debug, Clone, Copy)]
pub struct Ruling {
    /// The rule it pins, 1 to 5; 0 for one that follows from ordinary
    /// arithmetic.
    pub rule: u8,
    pub formula: &'static str,
    pub at: f64,
    pub worth: Worth,
}

impl Ruling {
    /// `1/x-1/x at 0`, what a list of failures calls it.
    pub fn name(&self) -> String {
        format!("{} at {}", self.formula, self.at)
    }
}

const fn case(rule: u8, formula: &'static str, at: f64, worth: Worth) -> Ruling {
    Ruling {
        rule,
        formula,
        at,
        worth,
    }
}

use Worth::{Exactly, Nearly};
const NONE: Worth = Worth::None;
const INF: f64 = f64::INFINITY;

/// The agreed cases.
pub const RULINGS: &[Ruling] = &[
    // 1. Steps that are not real numbers.
    case(1, "abs(sqrt(x))", -4.0, NONE),
    case(1, "abs(sqrt(x))", 4.0, Exactly(2.0)),
    case(1, "abs(sqrt(-4))", 0.0, NONE),
    case(1, "sqrt(x)^2", -2.0, NONE),
    case(1, "sin(arcsin(x))", 2.0, NONE),
    case(1, "i^2*x", 1.0, Exactly(-1.0)),
    // 2. Cancelling.
    case(2, "1/x-1/x", 0.0, NONE),
    case(2, "1/x-1/x", 2.0, Exactly(0.0)),
    case(2, "0*x^(-1)", 0.0, NONE),
    case(2, "x/x", 0.0, NONE),
    case(2, "x/x", 3.0, Exactly(1.0)),
    case(2, "x^0", 0.0, NONE),
    case(2, "x^0", 5.0, Exactly(1.0)),
    case(2, "e^(log(x))", -2.0, NONE),
    case(2, "log(x)/log(x)", 0.0, NONE),
    case(2, "x*log(x)", 0.0, NONE),
    // 3. Typed decimals at a jump.
    case(3, "floor(100x)", 0.29, Exactly(29.0)),
    case(3, "ceil(100x)", 0.07, Exactly(7.0)),
    case(3, "mod(x,0.1)", 0.3, Exactly(0.0)),
    case(3, "round(100x)", 1.005, Exactly(101.0)),
    case(3, "round(100*1.005)", 0.0, Exactly(101.0)),
    // 4. Exponents close to a fraction.
    case(4, "(-8)^x", 0.3333333333333333, Exactly(-2.0)),
    case(4, "(-8)^x", 0.333, NONE),
    case(4, "x^(1/3)", -8.0, Exactly(-2.0)),
    case(4, "x^(1/17)", -3.0, Nearly(-1.0667581171328453)),
    case(4, "x^(1/2)", -4.0, NONE),
    // 5. Infinity.
    case(5, "1/x", 0.0, Exactly(INF)),
    case(5, "-1/x", 0.0, Exactly(-INF)),
    case(5, "log(x)", 0.0, Exactly(-INF)),
    case(5, "-log10(x)", 0.0, Exactly(INF)),
    case(5, "log_2(x)+1", 0.0, Exactly(-INF)),
    case(5, "1/log(x)", 0.0, Exactly(0.0)),
    case(5, "e^(log(x))", 0.0, Exactly(0.0)),
    case(5, "csc(x)", 0.0, Exactly(INF)),
    case(5, "cot(x)", 0.0, Exactly(INF)),
    // Ordinary arithmetic.
    case(0, "arccot(x)", 0.0, Exactly(std::f64::consts::FRAC_PI_2)),
    case(0, "log_2(x)", 8.0, Exactly(3.0)),
    case(0, "x!", 5.0, Exactly(120.0)),
    case(0, "x^200-x^200", 100.0, Exactly(0.0)),
];
