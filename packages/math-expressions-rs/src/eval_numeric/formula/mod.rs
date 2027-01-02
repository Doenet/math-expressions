//! What a formula is worth: compile an expression once, evaluate it at many
//! points.
//!
//! The one evaluator for a caller that needs a number, in `f64`. A [`Formula`]
//! is compiled from the expression **as written**: nothing is cancelled, so
//! `1/x - 1/x` has no value at 0, where a canonical tree would make it 0. What
//! the caller's documents mean by a formula where mathematics leaves a choice
//! is declared by [`Rules`]; the defaults are what the rest of this crate does.
//! The agreed answers are the table in [`rulings`](super::rulings).
//!
//! [`Formula::eval`] gives the value at one point with a bound on its error,
//! [`Formula::value`] the same value without the bound, and
//! [`Formula::eval_many`] the same values for many points. None of them
//! allocates once its [`Scratch`] has grown, but for a function of more than
//! eight arguments that only the complex rules know (`mean`).
//!
//! No value is `NaN`. Unlike the certified tape
//! ([`certified_digits`](super::certified_digits)), which hands a hard point to
//! a slower tier, every point is answered here.
//!
//! ```
//! use math_expressions::eval_numeric::formula::{Formula, Rules, Scratch};
//! use math_expressions::TextToAst;
//! let e = TextToAst::new(Default::default()).convert("1/x - 1/x").unwrap();
//! let f = Formula::compile(&e, &["x"], Rules::AS_WRITTEN).unwrap();
//! let mut scratch = Scratch::default();
//! assert_eq!(f.eval(&[2.0], &mut scratch).val, 0.0);
//! assert!(f.eval(&[0.0], &mut scratch).val.is_nan());
//! ```

mod arith;
pub mod backward;
mod compile;
pub(crate) mod functions;
mod run;

pub use super::certified_digits::float_bounds::Approx64;
pub use functions::RealFn;

use crate::special_functions::FnDef;

/// What a formula means where mathematics leaves a choice.
///
/// The default is what [`evaluate_fast_f64`](crate::evaluate_fast_f64) does with
/// a step, so a caller turns on each rule it wants. (That one does not take a
/// formula as written, which here is no choice.)
#[derive(Debug, Clone, Copy, Default)]
pub struct Rules {
    /// A step that is not a real number has no value, unless the formula itself
    /// contains `i`: `abs(sqrt(-4))` has none. Off, steps are complex, and it
    /// is 2.
    pub real_steps: bool,
    /// An exponent that agrees to about 12 digits with a fraction with an odd
    /// denominator is that fraction, so a negative number has its real root.
    /// Off, only an exponent written as a fraction is.
    pub near_odd_roots: bool,
    /// A number is the decimal it is written as, also where a function jumps:
    /// `floor(100x)` at 0.29 is 29, though the product of the floats is less.
    pub exact_decimals: bool,
    /// `1/0` is infinite. Off, it has no value.
    pub infinite_poles: bool,
    /// `E` is a letter. Off, it is Euler's number.
    pub capital_e_is_a_letter: bool,
    /// Which inputs are missing. Off, one is a `NaN` like any other.
    pub missing: Option<Missing>,
}

/// A missing input, told apart from one with no value: a formula that reads one
/// is missing too, whatever it does with it.
#[derive(Debug, Clone, Copy)]
pub struct Missing {
    /// Whether an input is missing; only a `NaN` is.
    pub is: fn(f64) -> bool,
    /// What a formula that reads one is worth: a `NaN` the caller can tell.
    pub value: f64,
}

impl Rules {
    /// Every rule but [`Rules::missing`], which needs the caller's own mark.
    pub const AS_WRITTEN: Rules = Rules {
        real_steps: true,
        near_odd_roots: true,
        exact_decimals: true,
        infinite_poles: true,
        capital_e_is_a_letter: true,
        missing: None,
    };
}

/// Why an expression is not a formula for a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotAFormula {
    /// It has a blank in it.
    Blank,
    /// A part of it stands for no number: a relation, a tuple, a set.
    NotANumber,
    /// A function this crate has no values for.
    UnknownFunction,
    /// It has more than `max_tape_ops` operations.
    TooLarge,
}

/// One step of a formula, a program for a stack of values.
#[derive(Debug, Clone, Copy)]
enum Op {
    /// Push `consts[i]`.
    Const(u32),
    /// Push input `i`.
    Input(u32),
    /// Push `i`.
    I,
    /// Pop n, push their sum or their product.
    Add(u32),
    Mul(u32),
    Div,
    Neg,
    /// Raise to this power.
    PowInt(i32),
    /// Pop the exponent and the base, push the power.
    Pow,
    /// As `Pow`, for an exponent written as a fraction with an odd denominator;
    /// whether its numerator is odd.
    PowOddRoot(bool),
    /// Pop the base and the number, push the logarithm.
    LogBase,
    /// Pop n, push the function of them.
    Call(&'static FnDef, u32),
}

impl std::fmt::Debug for FnDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

/// An expression compiled for evaluation. See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Formula {
    ops: Vec<Op>,
    consts: Vec<Approx64>,
    rules: Rules,
    /// Whether `0^0` and the like have no value
    /// ([`ConstantPolicy::pow_strict`](crate::ConstantPolicy)).
    strict: bool,
    /// Whether its steps are complex numbers.
    complex: bool,
    /// Whether a function in it reads the error bound of its arguments.
    jumps: bool,
    /// The most values the stack holds.
    depth: usize,
}

/// A formula that is one operation on two of its inputs, by position. Most of a
/// document's are, and one is worked out on every tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfTwo {
    by: Arithmetic,
    pub inputs: [u32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arithmetic {
    Add,
    Sub,
    Mul,
    Div,
}

/// Memory an evaluation reuses.
#[derive(Debug, Clone, Default)]
pub struct Scratch {
    stack: Vec<Approx64>,
    complex: Vec<num_complex::Complex64>,
    columns: Vec<f64>,
}

impl Formula {
    /// Whether it reads input `i`.
    pub fn reads(&self, i: usize) -> bool {
        self.ops
            .iter()
            .any(|op| matches!(op, Op::Input(j) if *j as usize == i))
    }

    /// Its value, where it reads no input.
    pub fn constant(&self) -> Option<Approx64> {
        match self.ops[..] {
            [Op::Const(i)] => Some(self.finish(self.consts[i as usize])),
            _ => None,
        }
    }
}
