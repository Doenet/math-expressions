//! Evaluating a formula allocates nothing once its scratch has grown: it is
//! done for each of a document's formulas at each step of a drag.

use math_expressions::eval_numeric::formula::{Formula, Rules, Scratch};
use math_expressions::{TextToAst, TextToAstOptions};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        System.dealloc(at, layout)
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn evaluating_allocates_nothing() {
    for text in [
        "3x^2-2x+1",
        "sin(2x)/x+e^(-x^2)",
        "floor(100x)+mod(x,2)",
        "x^(1/3)+nCr(5,2)x",
        "i^2*x",
        "mean(x,2,3)",
    ] {
        let mut options = TextToAstOptions::default();
        options.applied_function_symbols.push("mean".to_string());
        let e = TextToAst::new(options).convert(text).unwrap();
        let f = Formula::compile(&e, &["x"], Rules::AS_WRITTEN).unwrap();
        let xs: Vec<f64> = (0..200).map(|i| f64::from(i) * 0.1).collect();
        let (mut out, mut scratch) = (vec![0.0; 200], Scratch::default());
        let mut all = |scratch: &mut Scratch| {
            f.eval_many(&[0.0], 0, &xs, &mut out, scratch);
            f.value(&[1.5], scratch);
            f.eval(&[1.5], scratch)
        };
        all(&mut scratch);
        let before = COUNT.with(Cell::get);
        all(&mut scratch);
        assert_eq!(COUNT.with(Cell::get) - before, 0, "{text}");
    }
}
