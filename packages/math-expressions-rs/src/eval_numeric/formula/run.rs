//! Evaluating a formula: at one point with error bounds, at many a column at a
//! time without them, and in complex steps.

use super::super::certified_digits::float_bounds::{Approx64, U};
use super::arith::{add, div, log_base, mul, pow, pow_err, pow_int, scaled, Powers, NONE};
use super::compile::arity;
use super::{Arithmetic, Formula, OfTwo, Op, RealFn, Scratch};
use crate::special_functions::FnDef;
use num_complex::Complex64;

/// How many points are evaluated together: few enough for the columns to stay
/// in the processor's nearest cache.
const BLOCK: usize = 64;

impl OfTwo {
    /// The bits [`Formula::eval`]'s value has at inputs worth `a` and `b`. Where
    /// it is `NaN`, that is asked: an input may be missing.
    #[inline]
    pub fn of(self, a: f64, b: f64) -> f64 {
        match self.by {
            Arithmetic::Add => a + b,
            Arithmetic::Sub => a - b,
            Arithmetic::Mul => a * b,
            Arithmetic::Div => a / b,
        }
    }
}

impl Formula {
    /// The one operation it is, if it is one of two inputs.
    pub fn of_two(&self) -> Option<OfTwo> {
        if self.complex || !self.rules.infinite_poles {
            return None;
        }
        let (by, a, b) = match self.ops[..] {
            [Op::Input(a), Op::Input(b), Op::Add(2)] => (Arithmetic::Add, a, b),
            [Op::Input(a), Op::Input(b), Op::Neg, Op::Add(2)] => (Arithmetic::Sub, a, b),
            [Op::Input(a), Op::Input(b), Op::Mul(2)] => (Arithmetic::Mul, a, b),
            [Op::Input(a), Op::Input(b), Op::Div] => (Arithmetic::Div, a, b),
            _ => return None,
        };
        let inputs = [a, b];
        Some(OfTwo { by, inputs })
    }

    /// Its value at `inputs`, in the order it was compiled with, and a bound on
    /// the error, infinite where none is known. The value is `NaN` where it has
    /// none.
    pub fn eval(&self, inputs: &[f64], scratch: &mut Scratch) -> Approx64 {
        if let Some(missing) = self.rules.missing {
            let reads = |op: &Op| matches!(op, Op::Input(i) if (missing.is)(inputs[*i as usize]));
            if inputs.iter().any(|&x| (missing.is)(x)) && self.ops.iter().any(reads) {
                return Approx64 {
                    val: missing.value,
                    err: f64::INFINITY,
                };
            }
        }
        if self.complex {
            return self.finish(self.complex_value(inputs, &mut scratch.complex));
        }
        let stack = &mut scratch.stack;
        stack.clear();
        stack.reserve(self.depth);
        for op in &self.ops {
            let value = match *op {
                Op::Const(i) => self.consts[i as usize],
                Op::Input(i) => self.input(inputs[i as usize]),
                _ => {
                    let at = stack.len() - arity(op);
                    let value = self.step(op, &stack[at..]);
                    stack.truncate(at);
                    value
                }
            };
            stack.push(value);
        }
        self.finish(stack[0])
    }

    /// [`Formula::eval`]'s value, without the error bound, which takes longer to
    /// work out than the value.
    pub fn value(&self, inputs: &[f64], scratch: &mut Scratch) -> f64 {
        // What reads the bounds needs them, and a complex step is its own.
        if self.complex || self.jumps {
            return self.eval(inputs, scratch).val;
        }
        let stack = &mut scratch.columns;
        stack.clear();
        for op in &self.ops {
            let at = stack.len() - arity(op);
            let value = match (*op, &stack[at..]) {
                (Op::Const(i), _) => self.consts[i as usize].val,
                (Op::Input(i), _) => {
                    let x = inputs[i as usize];
                    match self.rules.missing {
                        Some(missing) if x.is_nan() && (missing.is)(x) => return missing.value,
                        _ => x,
                    }
                }
                (Op::Add(_), xs) => xs[1..].iter().fold(xs[0], |a, b| a + b),
                (Op::Mul(_), xs) => xs[1..].iter().fold(xs[0], |a, b| a * b),
                (Op::Div, &[a, b]) => a / b,
                (Op::Neg, &[a]) => -a,
                (_, xs) => {
                    let of = |&val: &f64| Approx64 { val, err: 0.0 };
                    let mut few = [NONE; 8];
                    if xs.len() <= few.len() {
                        few.iter_mut().zip(xs).for_each(|(to, x)| *to = of(x));
                        self.step(op, &few[..xs.len()]).val
                    } else {
                        self.step(op, &xs.iter().map(of).collect::<Vec<_>>()).val
                    }
                }
            };
            stack.truncate(at);
            stack.push(value);
        }
        self.shown(stack[0])
    }

    /// Its value at each of `xs` for input `swept`, the other inputs as in
    /// `inputs`, into `out`: [`Formula::eval`]'s, without the error bounds.
    pub fn eval_many(
        &self,
        inputs: &[f64],
        swept: usize,
        xs: &[f64],
        out: &mut [f64],
        scratch: &mut Scratch,
    ) {
        // What reads the bounds needs them, and a complex step is its own.
        if self.complex || self.jumps {
            let mut at = std::mem::take(&mut scratch.columns);
            at.clear();
            at.extend_from_slice(inputs);
            for (out, &x) in out.iter_mut().zip(xs) {
                at[swept] = x;
                *out = self.eval(&at, scratch).val;
            }
            scratch.columns = at;
            return;
        }
        scratch.columns.resize(self.depth * BLOCK, 0.0);
        for (out, xs) in out.chunks_mut(BLOCK).zip(xs.chunks(BLOCK)) {
            self.block(inputs, swept, xs, out, &mut scratch.columns);
        }
        if let Some(missing) = self.rules.missing {
            let other = inputs
                .iter()
                .enumerate()
                .any(|(i, &x)| i != swept && (missing.is)(x) && self.reads(i));
            let sweeps = self.reads(swept);
            for (out, &x) in out.iter_mut().zip(xs) {
                if other || sweeps && (missing.is)(x) {
                    *out = missing.value;
                }
            }
        }
    }

    /// At most [`BLOCK`] points. `columns` holds the stack, a column of points
    /// for each value.
    fn block(
        &self,
        inputs: &[f64],
        swept: usize,
        xs: &[f64],
        out: &mut [f64],
        columns: &mut [f64],
    ) {
        let n = xs.len();
        let by = self.powers();
        let mut top = 0;
        for op in &self.ops {
            let count = arity(op);
            if count == 0 {
                let column = &mut columns[top * BLOCK..][..n];
                match *op {
                    Op::Const(i) => column.fill(self.consts[i as usize].val),
                    Op::Input(i) if i as usize == swept => column.copy_from_slice(xs),
                    Op::Input(i) => column.fill(inputs[i as usize]),
                    _ => column.fill(f64::NAN),
                }
                top += 1;
                continue;
            }
            top -= count;
            let (first, rest) = columns[top * BLOCK..].split_at_mut(BLOCK);
            let first = &mut first[..n];
            let each = |first: &mut [f64], f: &dyn Fn(f64) -> f64| {
                first.iter_mut().for_each(|a| *a = f(*a));
            };
            macro_rules! with_next {
                ($column:expr, |$a:ident, $b:ident| $value:expr) => {
                    for ($a, $b) in first.iter_mut().zip(&rest[$column * BLOCK..][..n]) {
                        *$a = $value;
                    }
                };
            }
            match *op {
                Op::Const(_) | Op::Input(_) | Op::I => unreachable!("pops nothing"),
                Op::Add(_) => (0..count - 1).for_each(|j| with_next!(j, |a, b| *a + *b)),
                Op::Mul(_) => (0..count - 1).for_each(|j| with_next!(j, |a, b| *a * *b)),
                Op::Div => with_next!(0, |a, b| *a / *b),
                Op::Neg => first.iter_mut().for_each(|a| *a = -*a),
                Op::PowInt(2) => first.iter_mut().for_each(|a| *a *= *a),
                Op::PowInt(k) if (-16..=16).contains(&k) && k != 0 => {
                    first.iter_mut().for_each(|a| *a = pow_int(*a, k))
                }
                Op::PowInt(k) => each(first, &|a| pow(a, f64::from(k), None, by)),
                Op::Pow => with_next!(0, |a, b| pow(*a, *b, None, by)),
                Op::PowOddRoot(odd) => with_next!(0, |a, b| pow(*a, *b, Some(odd), by)),
                Op::LogBase => with_next!(0, |a, b| log_base(*a, *b)),
                Op::Call(f, _) => match &f.real {
                    Some(RealFn::One { f, .. }) => first.iter_mut().for_each(|a| *a = f(*a)),
                    Some(RealFn::Fold(f)) => {
                        (0..count - 1).for_each(|j| with_next!(j, |a, b| f(*a, *b)))
                    }
                    _ => {
                        for i in 0..n {
                            let mut args = [NONE; 8];
                            let value = if count <= args.len() {
                                args[0].val = first[i];
                                for (j, arg) in args[1..count].iter_mut().enumerate() {
                                    arg.val = rest[j * BLOCK + i];
                                }
                                self.step(op, &args[..count]).val
                            } else {
                                let args: Vec<_> = (0..count)
                                    .map(|j| Approx64 {
                                        val: if j == 0 {
                                            first[i]
                                        } else {
                                            rest[(j - 1) * BLOCK + i]
                                        },
                                        err: f64::INFINITY,
                                    })
                                    .collect();
                                self.step(op, &args).val
                            };
                            first[i] = value;
                        }
                    }
                },
            }
            top += 1;
        }
        for (out, &v) in out.iter_mut().zip(&columns[..n]) {
            *out = self.shown(v);
        }
    }

    fn powers(&self) -> Powers {
        Powers {
            strict: self.strict,
            near: self.rules.near_odd_roots,
        }
    }

    /// An input's value: off by what rounding its decimal to a float took.
    #[inline]
    fn input(&self, x: f64) -> Approx64 {
        let exact = !self.rules.exact_decimals || x.fract() == 0.0 || !x.is_finite();
        Approx64 {
            val: x,
            err: if exact { 0.0 } else { x.abs() * U },
        }
    }

    /// A value as the rules give it: an infinite one is none unless they say.
    #[inline]
    fn shown(&self, v: f64) -> f64 {
        if v.is_infinite() && !self.rules.infinite_poles {
            f64::NAN
        } else {
            v
        }
    }

    /// A value and its error as the caller sees them.
    #[inline]
    pub(super) fn finish(&self, v: Approx64) -> Approx64 {
        let val = self.shown(v.val);
        Approx64 {
            val,
            err: if val.is_finite() && v.err.is_finite() {
                v.err
            } else {
                f64::INFINITY
            },
        }
    }

    /// `op`, which pops something, of the real numbers `xs`.
    #[inline]
    pub(super) fn step(&self, op: &Op, xs: &[Approx64]) -> Approx64 {
        match *op {
            Op::Const(_) | Op::Input(_) | Op::I => unreachable!("pops nothing"),
            Op::Add(_) => fold(xs, add),
            Op::Mul(_) => fold(xs, mul),
            Op::Div => div(xs[0], xs[1]),
            Op::Neg => Approx64 {
                val: -xs[0].val,
                err: xs[0].err,
            },
            Op::PowInt(k) => {
                let k = Approx64 {
                    val: f64::from(k),
                    err: 0.0,
                };
                self.power(xs[0], k, None)
            }
            Op::Pow => self.power(xs[0], xs[1], None),
            Op::PowOddRoot(odd) => self.power(xs[0], xs[1], Some(odd)),
            Op::LogBase => {
                let [x, b] = [xs[0], xs[1]];
                let val = log_base(x.val, b.val);
                let by = libm::log(b.val);
                Approx64 {
                    val,
                    err: scaled(1.0 / (x.val * by), x.err)
                        + scaled(val / (b.val * by), b.err)
                        + val.abs() * 8.0 * U,
                }
            }
            Op::Call(f, _) => match &f.real {
                Some(RealFn::One { f, df, ulps }) => {
                    let x = xs[0];
                    let val = f(x.val);
                    let steep = if x.err == 0.0 { 0.0 } else { df(x.val) };
                    Approx64 {
                        val,
                        err: scaled(steep, x.err) + val.abs() * U * ulps,
                    }
                }
                Some(RealFn::Fold(f)) => fold(xs, |a, b| Approx64 {
                    val: f(a.val, b.val),
                    err: a.err.max(b.err),
                }),
                Some(RealFn::Of { f, .. }) => f(xs, self.rules.exact_decimals),
                None => {
                    let mut zs = [Complex64::ZERO; 8];
                    let z = if xs.len() <= zs.len() {
                        for (z, x) in zs.iter_mut().zip(xs) {
                            z.re = x.val;
                        }
                        complex_call(f, &zs[..xs.len()])
                    } else {
                        let zs: Vec<_> = xs.iter().map(|x| Complex64::new(x.val, 0.0)).collect();
                        complex_call(f, &zs)
                    };
                    Approx64 {
                        val: real(z),
                        err: f64::INFINITY,
                    }
                }
            },
        }
    }

    #[inline]
    fn power(&self, a: Approx64, b: Approx64, written: Option<bool>) -> Approx64 {
        let val = pow(a.val, b.val, written, self.powers());
        Approx64 {
            val,
            err: pow_err(a, b, val),
        }
    }

    /// Its value by complex steps, with no bound on the error. A step from real
    /// numbers to a real number is that of real steps.
    fn complex_value(&self, inputs: &[f64], stack: &mut Vec<Complex64>) -> Approx64 {
        let exact = |re: f64| Complex64::new(re, 0.0);
        stack.clear();
        for op in &self.ops {
            let at = stack.len() - arity(op);
            let value = match *op {
                Op::Const(i) => exact(self.consts[i as usize].val),
                Op::Input(i) => exact(inputs[i as usize]),
                Op::I => Complex64::I,
                _ => self
                    .real_step(op, &stack[at..])
                    .map_or_else(|| self.complex_step(op, &stack[at..]), exact),
            };
            stack.truncate(at);
            stack.push(value);
        }
        Approx64 {
            val: real(Some(stack[0])),
            err: f64::INFINITY,
        }
    }

    /// `op` of `zs` where they and its value are real.
    fn real_step(&self, op: &Op, zs: &[Complex64]) -> Option<f64> {
        let mut xs = [NONE; 8];
        if zs.len() > xs.len() || zs.iter().any(|z| z.im != 0.0) {
            return None;
        }
        for (x, z) in xs.iter_mut().zip(zs) {
            *x = self.input(z.re);
        }
        let value = self.step(op, &xs[..zs.len()]).val;
        (!value.is_nan()).then_some(value)
    }

    fn complex_step(&self, op: &Op, zs: &[Complex64]) -> Complex64 {
        let nan = Complex64::new(f64::NAN, 0.0);
        let value = match *op {
            Op::Const(_) | Op::Input(_) | Op::I => unreachable!("pops nothing"),
            Op::Add(_) => zs.iter().sum(),
            Op::Mul(_) => zs.iter().product(),
            Op::Div => zs[0] / zs[1],
            Op::Neg => -zs[0],
            Op::PowInt(0) if zs[0] == Complex64::ZERO && self.strict => nan,
            Op::PowInt(k) => zs[0].powi(k),
            Op::Pow | Op::PowOddRoot(_) => {
                let [a, b] = [zs[0], zs[1]];
                if a.re.is_nan() || b.re.is_nan() {
                    nan
                } else if b.im == 0.0 && b.re.fract() == 0.0 && b.re.abs() <= 1e9 {
                    return self.complex_step(&Op::PowInt(b.re as i32), &[a]);
                } else {
                    a.powc(b)
                }
            }
            Op::LogBase => zs[0].ln() / zs[1].ln(),
            Op::Call(f, _) => complex_call(f, zs).unwrap_or(nan),
        };
        // On the real axis, from above: the side its roots and logarithms take.
        if value.im == 0.0 {
            Complex64::new(value.re, 0.0)
        } else {
            value
        }
    }
}

#[inline]
fn fold(xs: &[Approx64], f: impl Fn(Approx64, Approx64) -> Approx64) -> Approx64 {
    xs[1..].iter().fold(xs[0], |a, &b| f(a, b))
}

/// `f` of `zs` by its complex rule.
fn complex_call(f: &FnDef, zs: &[Complex64]) -> Option<Complex64> {
    match (zs, f.evaln, f.eval1, f.eval2) {
        (zs, Some(f), _, _) => f(zs),
        ([z], _, Some(f), _) => f(*z),
        ([a, b], _, _, Some(f)) => f(*a, *b),
        _ => None,
    }
}

/// The real number `z` is, but for roundoff, or none.
fn real(z: Option<Complex64>) -> f64 {
    match z {
        Some(z) if z.im.abs() <= 1e-12 * z.re.abs().max(1.0) => z.re,
        _ => f64::NAN,
    }
}
