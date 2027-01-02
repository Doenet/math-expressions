//! Working backward: what one input of a formula has to be for the formula to
//! be worth what is wanted.
//!
//! Each step is undone in one place ([`solve`]), which gives the input as an
//! expression of what is wanted and of the other inputs: for `2x + y` and a
//! wanted `w`, `x` is `(w - y)/2`. A caller that holds mathematics puts its
//! values in and simplifies; one that holds numbers compiles the answer
//! ([`Backward`]).

use super::{Formula, NotAFormula, Rules, Scratch};
use crate::expr::Expr;
use crate::special_functions as defs;

/// Which steps are undone. Sums, products, quotients and signs always are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    /// Only these, and no quotient by what changes: every step gives what is
    /// wanted exactly, whatever mathematics that is.
    Arithmetic,
    /// A quotient by what changes too, and the functions of numbers that have
    /// one answer (`sqrt`) or a nearest one: for `round`, `floor`, `abs`,
    /// `min`, `max` and `clamp`, the wanted number as the function leaves it.
    Functions,
}

/// What has to hold for an answer of [`solve`] to be one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// A finite number.
    Finite,
    /// A finite number that is not 0.
    Divisor,
    /// A number that is not negative.
    NotNegative,
}

/// The answer of [`solve`].
#[derive(Debug, Clone)]
pub struct Solved {
    /// The input it is for.
    pub input: String,
    /// What the input has to be.
    pub to: Expr,
    /// What has to hold of these for that.
    pub needs: Vec<(Need, Expr)>,
}

/// Solve `e` for the one input that changes, `e` being worth `wanted`.
///
/// `changes` says of a symbol whether it is an input that changes, and
/// `written` whether it is one that may be written (and so changes). There is no
/// answer where two parts of a sum, a product or a quotient change: neither is
/// the one that is meant. Of the arguments of `min` and `max`, the first that
/// can be written is.
pub fn solve(
    e: &Expr,
    wanted: &Expr,
    through: Through,
    changes: &dyn Fn(&str) -> bool,
    written: &dyn Fn(&str) -> bool,
) -> Option<Solved> {
    let by = By {
        through,
        changes,
        written,
    };
    let mut needs = Vec::new();
    let (mut e, mut wanted) = (e, wanted.clone());
    loop {
        if let Expr::Sym(s) = e {
            let input = s.name().to_string();
            return written(&input).then_some(Solved {
                input,
                to: wanted,
                needs,
            });
        }
        let at = by.part(e)?;
        (e, wanted) = match e {
            Expr::Neg(x) => (&**x, Expr::Neg(Box::new(wanted))),
            Expr::Add(xs) => {
                let others = but(xs, at);
                let rest = match others.is_empty() {
                    true => wanted,
                    false => {
                        let others = Expr::Add(others);
                        needs.push((Need::Finite, others.clone()));
                        Expr::Add(vec![wanted, Expr::Neg(Box::new(others))])
                    }
                };
                (&xs[at], rest)
            }
            Expr::Mul(xs) => {
                let k = Expr::Mul(but(xs, at));
                needs.push((Need::Divisor, k.clone()));
                (&xs[at], Expr::Div(Box::new(wanted), Box::new(k)))
            }
            Expr::Div(a, b) if at == 0 => {
                needs.push((Need::Divisor, (**b).clone()));
                (&**a, Expr::Mul(vec![wanted, (**b).clone()]))
            }
            Expr::Div(a, b) => {
                needs.push((Need::Divisor, (**a).clone()));
                needs.push((Need::Divisor, wanted.clone()));
                (&**b, Expr::Div(a.clone(), Box::new(wanted)))
            }
            Expr::Apply(head, xs) => {
                let of = |mut args: Vec<Expr>, wanted: Expr| {
                    args[at] = wanted;
                    Expr::Apply(head.clone(), args)
                };
                let to = match function(head)? {
                    "sqrt" => {
                        needs.push((Need::NotNegative, wanted.clone()));
                        Expr::Pow(Box::new(wanted), Box::new(Expr::int(2)))
                    }
                    "abs" => {
                        needs.push((Need::Finite, wanted.clone()));
                        Expr::Apply(Box::new(Expr::sym("max")), vec![wanted, Expr::int(0)])
                    }
                    "round" | "floor" | "clamp" => {
                        needs.push((Need::Finite, wanted.clone()));
                        of(xs.clone(), wanted)
                    }
                    _ => of(xs.clone(), wanted),
                };
                (&xs[at], to)
            }
            _ => return None,
        };
    }
}

struct By<'a> {
    through: Through,
    changes: &'a dyn Fn(&str) -> bool,
    written: &'a dyn Fn(&str) -> bool,
}

impl By<'_> {
    fn changes(&self, e: &Expr) -> bool {
        e.any_subexpr(&|e| matches!(e, Expr::Sym(s) if (self.changes)(&s.name())))
    }

    /// Whether `e` can be made what is wanted.
    fn leads(&self, e: &Expr) -> bool {
        match e {
            Expr::Sym(s) => (self.written)(&s.name()),
            _ => self.part(e).is_some(),
        }
    }

    /// Which part of `e` changes to make it what is wanted.
    fn part(&self, e: &Expr) -> Option<usize> {
        /// The one that changes, if it can be written.
        fn one<'a>(by: &By<'_>, xs: impl Iterator<Item = &'a Expr>) -> Option<usize> {
            let mut changing = xs.enumerate().filter(|(_, x)| by.changes(x));
            let (at, x) = changing.next()?;
            (changing.next().is_none() && by.leads(x)).then_some(at)
        }
        let functions = self.through == Through::Functions;
        match e {
            Expr::Neg(x) => one(self, std::iter::once(&**x)),
            Expr::Add(xs) | Expr::Mul(xs) => one(self, xs.iter()),
            Expr::Div(a, b) => one(self, [&**a, b].into_iter()).filter(|&at| functions || at == 0),
            Expr::Apply(head, xs) if functions => match (function(head)?, &xs[..]) {
                ("sqrt" | "abs" | "round" | "floor", [x]) => self.leads(x).then_some(0),
                // To a fixed place.
                ("round", [x, _]) => self.leads(x).then_some(0),
                ("clamp", [x, _, _]) => self.leads(x).then_some(0),
                ("min" | "max", xs) => xs.iter().position(|x| self.leads(x)),
                _ => None,
            },
            _ => None,
        }
    }
}

/// The name of the function `head` is.
fn function(head: &Expr) -> Option<&'static str> {
    match head {
        Expr::Sym(s) => defs::lookup(&s.name()).map(|f| f.name),
        _ => None,
    }
}

fn but(xs: &[Expr], at: usize) -> Vec<Expr> {
    let others = xs.iter().enumerate().filter(|&(i, _)| i != at);
    others.map(|(_, x)| x.clone()).collect()
}

/// An answer of [`solve`], compiled for numbers.
#[derive(Debug, Clone)]
pub struct Backward {
    /// The position of the input it writes.
    pub input: usize,
    to: Formula,
    needs: Vec<(Need, Formula)>,
}

impl Backward {
    /// `e` as a formula of `inputs`, solved for the one that changes;
    /// `changes` and `written` are by position, as in [`solve`]. None where no
    /// input is the one meant.
    pub fn compile(
        e: &Expr,
        inputs: &[&str],
        rules: Rules,
        changes: &dyn Fn(usize) -> bool,
        written: &dyn Fn(usize) -> bool,
    ) -> Option<Backward> {
        let at = |name: &str| inputs.iter().position(|i| *i == name);
        // A name no input has.
        let mut wanted = String::from("wanted");
        while inputs.contains(&&*wanted) {
            wanted.push('\'');
        }
        let solved = solve(
            e,
            &Expr::sym(&wanted),
            Through::Functions,
            &|s| at(s).is_some_and(changes),
            &|s| at(s).is_some_and(written),
        )?;
        let names: Vec<&str> = inputs.iter().copied().chain([&*wanted]).collect();
        let formula =
            |e: &Expr| -> Result<Formula, NotAFormula> { Formula::compile(e, &names, rules) };
        Some(Backward {
            input: at(&solved.input)?,
            to: formula(&solved.to).ok()?,
            needs: solved
                .needs
                .iter()
                .map(|(need, e)| Ok((*need, formula(e)?)))
                .collect::<Result<_, NotAFormula>>()
                .ok()?,
        })
    }

    /// What its input has to be for the formula to be worth the last of
    /// `inputs`, the others as they are. None where nothing makes it that.
    pub fn eval(&self, inputs: &[f64], scratch: &mut Scratch) -> Option<f64> {
        for (need, f) in &self.needs {
            let v = f.eval(inputs, scratch).val;
            let holds = match need {
                Need::Finite => v.is_finite(),
                Need::Divisor => v.is_finite() && v != 0.0,
                Need::NotNegative => v >= 0.0,
            };
            if !holds {
                return None;
            }
        }
        Some(self.to.eval(inputs, scratch).val)
    }
}
