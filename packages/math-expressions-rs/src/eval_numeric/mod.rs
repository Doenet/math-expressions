//! Numeric evaluation of expression trees, three ways:
//!
//! - [`complex`] — the f64 complex-plane sampler (`eval_complex`), the minimal
//!   slice the equality tester (and the assumptions/analytic checks) need.
//! - [`certified_digits`] — arbitrary-precision evaluation that returns as many
//!   *certified* correct significant digits as requested, or reports it cannot.
//! - [`formula`] — an expression compiled as written and evaluated in f64, by
//!   declared rules, with an error bound: what a formula is worth.
//! - [`rulings`] — agreed cases of what a formula is worth, as a table of tests.
//!
//! All are CAS-internal infrastructure, *not* mathjs shims: the Doenet-facing
//! `me.math` replacements (`mod`/`gcd`/`lcm`, statistics, `lusolve`, `eigs`,
//! `dopri`) live in [`crate::mathjs_compat`].

pub mod certified_digits;
pub mod complex;
pub mod formula;
pub mod rulings;
