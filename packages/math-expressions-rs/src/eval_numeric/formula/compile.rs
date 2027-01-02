//! Expression → formula. A postorder walk with a stack of its own, as the
//! certified tape's (`certified_digits::tape`), but of the tree as written.

use super::super::certified_digits::float_bounds::const_approx;
use super::super::complex::odd_root_exponent;
use super::{Approx64, Formula, NotAFormula, Op, RealFn, Rules};
use crate::expr::{Expr, MathConst};
use crate::num::Number;
use crate::special_functions::{self as defs, FnDef};
use std::borrow::Cow;

enum Task<'a> {
    Visit(&'a Expr),
    Emit(Op),
}

/// A formula being compiled.
struct Build {
    f: Formula,
    /// What each of its constants is exactly, where the rules ask for that and
    /// it is known: `(1000.3 - 1000)/0.1` is 3, where the floats give less.
    exact: Vec<Option<Number>>,
}

impl Formula {
    /// `e` as a formula of `inputs`, whose order is that of the values it is
    /// evaluated at. An input's name is the input whatever else it could mean.
    /// A symbol that is no input and no constant has no value.
    pub fn compile(e: &Expr, inputs: &[&str], rules: Rules) -> Result<Formula, NotAFormula> {
        let e = &*plain(e);
        // Before anything else a part of it is: what has a blank is unfinished.
        if e.any_subexpr(&|e| matches!(e, Expr::Blank | Expr::Const(MathConst::None))) {
            return Err(NotAFormula::Blank);
        }
        let f = Formula {
            ops: Vec::new(),
            consts: Vec::new(),
            rules,
            strict: crate::constant_policy::current().pow_strict,
            // Known before the first step: one without a real value is not none.
            complex: !rules.real_steps || e.any_subexpr(&|e| is_i(e, inputs)),
            jumps: false,
            depth: 0,
        };
        let mut b = Build {
            f,
            exact: Vec::new(),
        };
        let most = crate::resource_limits::current().max_tape_ops;
        let mut tasks = vec![Task::Visit(e)];
        while let Some(task) = tasks.pop() {
            match task {
                Task::Visit(e) => b.visit(e, inputs, &mut tasks)?,
                Task::Emit(op) => b.push(op),
            }
            if b.f.ops.len() > most {
                return Err(NotAFormula::TooLarge);
            }
        }
        let mut f = b.f;
        let mut height = 0;
        for op in &f.ops {
            height = height + 1 - arity(op);
            f.depth = f.depth.max(height);
        }
        Ok(f)
    }
}

impl Build {
    fn visit<'a>(
        &mut self,
        e: &'a Expr,
        inputs: &[&str],
        tasks: &mut Vec<Task<'a>>,
    ) -> Result<(), NotAFormula> {
        /// `op` of `xs`, the first to be evaluated first.
        fn of<'a>(op: Op, xs: impl DoubleEndedIterator<Item = &'a Expr>, to: &mut Vec<Task<'a>>) {
            to.push(Task::Emit(op));
            to.extend(xs.rev().map(Task::Visit));
        }
        match e {
            Expr::Num(n) => {
                let exact = (self.f.rules.exact_decimals && !n.is_inexact()).then(|| n.clone());
                self.constant_value(const_approx(n), exact)
            }
            Expr::Const(c) => match c {
                MathConst::Pi => self.number(std::f64::consts::PI),
                MathConst::E => self.number(std::f64::consts::E),
                MathConst::I => self.push(Op::I),
                MathConst::Inf => self.number(f64::INFINITY),
                MathConst::NegInf => self.number(f64::NEG_INFINITY),
                MathConst::NaN => self.number(f64::NAN),
                MathConst::None => unreachable!("refused above"),
            },
            Expr::RootOf { poly, index } => {
                let z = crate::polynomials::rootof::numeric_root(poly, *index);
                self.number(z.filter(|z| z.im == 0.0).map_or(f64::NAN, |z| z.re))
            }
            Expr::Sym(s) => {
                let name = s.name();
                match inputs.iter().position(|i| *i == name) {
                    Some(i) => self.push(Op::Input(i as u32)),
                    None => self.symbol(&name),
                }
            }
            Expr::Add(xs) => of(Op::Add(xs.len() as u32), xs.iter(), tasks),
            Expr::Mul(xs) => of(Op::Mul(xs.len() as u32), xs.iter(), tasks),
            Expr::Div(a, b) => of(Op::Div, [&**a, b].into_iter(), tasks),
            Expr::Neg(a) => of(Op::Neg, std::iter::once(&**a), tasks),
            Expr::Pow(a, b) => {
                if is_e(a, inputs) {
                    of(
                        Op::Call(&defs::exp_log::EXP, 1),
                        std::iter::once(&**b),
                        tasks,
                    )
                } else if let Some(k) = whole(b) {
                    of(Op::PowInt(k), std::iter::once(&**a), tasks)
                } else {
                    let op = match odd_root_exponent(b) {
                        Some(p) => Op::PowOddRoot(p % 2 != 0),
                        None => Op::Pow,
                    };
                    of(op, [&**a, b].into_iter(), tasks)
                }
            }
            Expr::Apply(head, xs) => {
                let op = match (&**head, &xs[..]) {
                    (Expr::Index(f, base), [x]) if names(f, "log") => {
                        return {
                            of(Op::LogBase, [x, &**base].into_iter(), tasks);
                            Ok(())
                        }
                    }
                    // As in the library: `log(8, 2)` is kept as written.
                    (f, [_, _]) if names(f, "log") => return Err(NotAFormula::UnknownFunction),
                    // `sin^2(x)` is `sin(x)^2`, and `sin^(-1)(x)` its inverse.
                    (Expr::Pow(f, k), xs) => {
                        let Expr::Sym(s) = &**f else {
                            return Err(NotAFormula::UnknownFunction);
                        };
                        let name = s.name();
                        let canonical = defs::canonical_name(&name).unwrap_or(&name);
                        if let (Some(-1), Some(inverse)) = (whole(k), defs::inverse_of(canonical)) {
                            call(inverse, xs.len())?
                        } else {
                            let outer = match whole(k) {
                                Some(k) => Op::PowInt(k),
                                None => {
                                    tasks.push(Task::Emit(Op::Pow));
                                    tasks.push(Task::Visit(k));
                                    of(call(&name, xs.len())?, xs.iter(), tasks);
                                    return Ok(());
                                }
                            };
                            tasks.push(Task::Emit(outer));
                            call(&name, xs.len())?
                        }
                    }
                    (Expr::Sym(s), xs) => call(&s.name(), xs.len())?,
                    _ => return Err(NotAFormula::UnknownFunction),
                };
                of(op, xs.iter(), tasks)
            }
            _ => return Err(NotAFormula::NotANumber),
        }
        Ok(())
    }

    /// A symbol that is no input.
    fn symbol(&mut self, name: &str) {
        let policy = crate::constant_policy::current();
        match name {
            "pi" | "π" if policy.define_pi => self.number(std::f64::consts::PI),
            "e" if policy.define_e => self.number(std::f64::consts::E),
            "i" if policy.define_i => self.push(Op::I),
            "E" if self.f.rules.capital_e_is_a_letter => self.number(f64::NAN),
            _ => self.number(crate::expr::sym::mathjs_constant(name).unwrap_or(f64::NAN)),
        }
    }

    /// An irrational constant, or one of no size.
    fn number(&mut self, val: f64) {
        let err = if val.is_finite() {
            val.abs() * super::super::certified_digits::float_bounds::U
        } else {
            0.0
        };
        self.constant_value(Approx64 { val, err }, None)
    }

    fn constant_value(&mut self, c: Approx64, exact: Option<Number>) {
        self.f.consts.push(c);
        self.exact.push(exact);
        self.f.ops.push(Op::Const(self.f.consts.len() as u32 - 1));
    }

    /// Append `op`, or the value it has where it reads constants alone.
    fn push(&mut self, op: Op) {
        let f = &mut self.f;
        if let Op::Call(of, _) = op {
            f.jumps |= matches!(of.real, Some(RealFn::Of { jumps: true, .. }));
        }
        let n = arity(&op);
        let at = f.ops.len() - n;
        let constant = n > 0 && f.ops[at..].iter().all(|op| matches!(op, Op::Const(_)));
        if constant {
            // The constants the last steps push are the last ones held.
            let from = f.consts.len() - n;
            let exact = exactly(&op, &self.exact[from..]);
            let step = f.step(&op, &f.consts[from..]);
            let val = match &exact {
                // An exact zero has no sign; `-0` as written has one.
                Some(n) if !(n.is_zero() && step.val == 0.0) => const_approx(n),
                _ => step,
            };
            // In complex steps, one with no real value may have another.
            if !(f.complex && val.val.is_nan()) {
                f.ops.truncate(at);
                f.consts.truncate(from);
                self.exact.truncate(from);
                return self.constant_value(val, exact);
            }
        }
        f.ops.push(op);
    }
}

/// What `op` of `xs` is exactly, where arithmetic gives it. None also where it
/// divides by 0 or raises it to no positive power, which the rules decide.
fn exactly(op: &Op, xs: &[Option<Number>]) -> Option<Number> {
    let fold = |by: fn(&Number, &Number) -> Number| {
        let (first, rest) = xs.split_first()?;
        rest.iter()
            .try_fold(first.clone()?, |a, x| Some(by(&a, x.as_ref()?)))
    };
    match (op, xs) {
        (Op::Add(_), _) => fold(Number::add),
        (Op::Mul(_), _) => fold(Number::mul),
        (Op::Div, [a, b]) => a.as_ref()?.checked_div(b.as_ref()?),
        (Op::Neg, [a]) => Some(a.as_ref()?.neg()),
        (Op::PowInt(k), [Some(a)]) if *k > 0 || !a.is_zero() => a.checked_pow_int(i64::from(*k)),
        _ => None,
    }
}

/// How many values `op` pops.
pub(super) fn arity(op: &Op) -> usize {
    match op {
        Op::Const(_) | Op::Input(_) | Op::I => 0,
        Op::Add(n) | Op::Mul(n) | Op::Call(_, n) => *n as usize,
        Op::Neg | Op::PowInt(_) => 1,
        Op::Div | Op::Pow | Op::PowOddRoot(_) | Op::LogBase => 2,
    }
}

/// The step that applies the function `name` to `n` values.
fn call(name: &str, n: usize) -> Result<Op, NotAFormula> {
    let f: &'static FnDef = defs::lookup(name).ok_or(NotAFormula::UnknownFunction)?;
    let takes = match &f.real {
        Some(RealFn::One { .. }) => n == 1,
        Some(RealFn::Fold(_)) => n >= 1,
        Some(RealFn::Of { least, most, .. }) => (*least..=*most).contains(&n),
        None => match n {
            _ if f.evaln.is_some() => true,
            1 => f.eval1.is_some(),
            2 => f.eval2.is_some(),
            _ => false,
        },
    };
    match takes {
        true => Ok(Op::Call(f, n as u32)),
        false => Err(NotAFormula::UnknownFunction),
    }
}

/// Whether `e` is the function `name`, by any of its spellings.
fn names(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Sym(s) if defs::lookup(&s.name()).is_some_and(|f| f.name == name))
}

/// Whether `e` is Euler's number.
fn is_e(e: &Expr, inputs: &[&str]) -> bool {
    match e {
        Expr::Const(MathConst::E) => true,
        Expr::Sym(s) => {
            s.name() == "e" && crate::constant_policy::current().define_e && !inputs.contains(&"e")
        }
        _ => false,
    }
}

/// Whether `e` is the imaginary unit.
fn is_i(e: &Expr, inputs: &[&str]) -> bool {
    match e {
        Expr::Const(MathConst::I) => true,
        Expr::Sym(s) => {
            s.name() == "i" && crate::constant_policy::current().define_i && !inputs.contains(&"i")
        }
        _ => false,
    }
}

/// The whole number `e` is written as, if a float holds it.
fn whole(e: &Expr) -> Option<i32> {
    match e {
        Expr::Num(Number::Int(k)) => i32::try_from(*k).ok(),
        Expr::Neg(e) => whole(e)?.checked_neg(),
        _ => None,
    }
}

/// `e` with its notation for arithmetic written out: a unit is its value (`50%`
/// is `50/100`, and the `$` of `$5` only marks it), `binom(n,k)` is `nCr(n,k)`,
/// a function of a list is one of its items, and a determinant its expansion.
fn plain(e: &Expr) -> Cow<'_, Expr> {
    fn notation(e: &Expr) -> bool {
        match e {
            Expr::OtherOp(..) => true,
            Expr::Apply(_, xs) => matches!(xs[..], [Expr::Seq(..) | Expr::Matrix(_)]),
            _ => false,
        }
    }
    fn write_out(e: &Expr) -> Expr {
        match e {
            Expr::OtherOp(name, xs) => match (name.name().as_str(), &xs[..]) {
                ("binom", [_, _]) => Expr::Apply(
                    Box::new(Expr::sym("nCr")),
                    xs.iter().map(write_out).collect(),
                ),
                ("unit", [Expr::Sym(s), x]) if s.name() == "$" => write_out(x),
                ("unit", _) => match crate::normalize::desugar_units(e) {
                    Expr::OtherOp(name, xs) => Expr::OtherOp(name, xs),
                    plain => write_out(&plain),
                },
                _ => e.clone(),
            },
            Expr::Apply(head, xs) => {
                if let Some(reduced) = crate::matrix::scalar_reduction(head, xs) {
                    return write_out(&reduced);
                }
                let spread = crate::normalize::spread_list_argument(head, xs);
                let xs = spread.as_deref().unwrap_or(xs);
                Expr::Apply(head.clone(), xs.iter().map(write_out).collect())
            }
            _ => crate::expr::map_children(e, write_out),
        }
    }
    if e.any_subexpr(&notation) {
        Cow::Owned(write_out(e))
    } else {
        Cow::Borrowed(e)
    }
}
