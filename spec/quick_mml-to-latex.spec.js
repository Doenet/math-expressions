import mmlToLatex from "../lib/converters/mml-to-latex";
import me from "../lib/math-expressions";

const converter = new mmlToLatex();

const objectsToTest = [
  {
    mml: "<mrow><mrow><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mrow><mn>4</mn><mo>&invisibletimes;</mo><mi>x</mi></mrow><mo>+</mo><mn>4</mn></mrow><mo>=</mo><mn>0</mn></mrow>",
    latex: "((x^{2} + (4 &invisibletimes; x) + 4) = 0)",
  },
  // <mroot> is radicand first, index second
  {
    mml: "<mroot><mi>x</mi><mn>3</mn></mroot>",
    latex: "\\sqrt[3]{x}",
  },
  {
    mml: "<mroot><msup><mi>n</mi><mn>2</mn></msup><mi>n</mi></mroot>",
    latex: "\\sqrt[n]{n^{2}}",
  },
  // MathJax writes primes as superscript prime marks
  {
    mml: "<msup><mi>y</mi><mo>&#x2032;</mo></msup>",
    latex: "y'",
  },
  {
    mml: '<msup><mi>y</mi><mo data-mjx-alternate="1">&#x2033;</mo></msup>',
    latex: "y''",
  },
  {
    mml: "<msup><mi>y</mi><mo>&#x2034;</mo></msup>",
    latex: "y'''",
  },
  {
    mml: '<msup><mi>y</mi><mrow class="MJX-TeXAtom-ORD"><mi class="MJX-variant" mathvariant="normal">&#x2032;</mi></mrow></msup>',
    latex: "y'",
  },
  // an ordinary superscript is still a power
  {
    mml: "<msup><mi>y</mi><mn>2</mn></msup>",
    latex: "y^{2}",
  },
  // MathJax renders a TeX * as U+2217 ASTERISK OPERATOR
  {
    mml: "<mrow><mn>2</mn><mo>&#x2217;</mo><mi>x</mi></mrow>",
    latex: "(2 \\cdot x)",
  },
];

for (let objectToTest of objectsToTest) {
  test("parses " + objectToTest.mml + " to " + objectToTest.latex, () => {
    expect(converter.convert(objectToTest.mml)).toEqual(objectToTest.latex);
  });
}

// End to end: MathML exactly as MathJax 2.7 (toMathML) and MathJax 4 (tex2mml)
// produce it for the TeX on the left must mean the same as the text on the right.
const MJ = 'xmlns="http://www.w3.org/1998/Math/MathML"';
const fromMmlCases = [
  [
    "\\sqrt[3]{x}",
    `<math ${MJ}><mroot><mi>x</mi><mn>3</mn></mroot></math>`,
    "x^(1/3)",
  ],
  [
    "\\sqrt[n]{n^2}",
    `<math ${MJ}><mroot data-latex="\\sqrt[n]{n^2}"><msup data-latex="n^2"><mi data-latex="n">n</mi><mn data-latex="2">2</mn></msup><mi data-latex="n">n</mi></mroot></math>`,
    "n^(2/n)",
  ],
  ["y'", `<math ${MJ}><msup><mi>y</mi><mo>&#x2032;</mo></msup></math>`, "y'"],
  [
    "y''+2y+2xy'",
    `<math ${MJ}><msup><mi>y</mi><mo>&#x2033;</mo></msup><mo>+</mo><mn>2</mn><mi>y</mi><mo>+</mo><mn>2</mn><mi>x</mi><msup><mi>y</mi><mo>&#x2032;</mo></msup></math>`,
    "y''+2y+2xy'",
  ],
  [
    "f'(c)(x-2)+1",
    `<math ${MJ}><msup><mi>f</mi><mo data-mjx-alternate="1">&#x2032;</mo></msup><mo stretchy="false">(</mo><mi>c</mi><mo stretchy="false">)</mo><mo stretchy="false">(</mo><mi>x</mi><mo>&#x2212;</mo><mn>2</mn><mo stretchy="false">)</mo><mo>+</mo><mn>1</mn></math>`,
    "f'(c)(x-2)+1",
  ],
  [
    "(-190/81)*x + 271/81",
    `<math ${MJ}><mo stretchy="false">(</mo><mo>&#x2212;</mo><mn>190</mn><mrow class="MJX-TeXAtom-ORD"><mo>/</mo></mrow><mn>81</mn><mo stretchy="false">)</mo><mo>&#x2217;<!-- ∗ --></mo><mi>x</mi><mo>+</mo><mn>271</mn><mrow class="MJX-TeXAtom-ORD"><mo>/</mo></mrow><mn>81</mn></math>`,
    "-190x/81 + 271/81",
  ],
];

for (let [tex, mml, text] of fromMmlCases) {
  test(`fromMml of MathJax's MathML for ${tex} equals ${text}`, () => {
    expect(me.fromMml(mml).equals(me.fromText(text))).toBe(true);
  });
}

// MathJax 4's tex2mml marks implied multiplication with INVISIBLE TIMES and
// adds semantic attributes; both must be read.
test("fromMml reads MathJax 4's invisible times (n x^{n-1})", () => {
  const mml =
    `<math ${MJ} data-latex="n x^{n-1}" data-semantic-type="infixop">` +
    `<mi data-latex="n">n</mi>` +
    `<mo data-semantic-type="operator" data-semantic-role="multiplication">&#x2062;</mo>` +
    `<msup data-latex="x^{n-1}"><mi data-latex="x">x</mi>` +
    `<mrow data-mjx-texclass="ORD"><mi>n</mi><mo>&#x2212;</mo><mn>1</mn></mrow></msup></math>`;
  expect(me.fromMml(mml).equals(me.fromText("n x^(n-1)"))).toBe(true);
  expect(me.fromMml(mml).equals(me.fromText("n x^n"))).toBe(false);
});

test("fromMml reads invisible times written as a character", () => {
  const mml = `<math ${MJ}><mn>2</mn><mo>⁢</mo><mi>x</mi></math>`;
  expect(me.fromMml(mml).equals(me.fromText("2x"))).toBe(true);
});

// \dfrac, \tfrac and \displaystyle come back wrapped in <mstyle>; the wrapper
// and its contents used to vanish, so \dfrac{x}{2}+1 read as 1.
test("fromMml keeps what is inside <mstyle> (\\dfrac)", () => {
  const mml =
    `<math ${MJ}><mstyle displaystyle="true" scriptlevel="0">` +
    `<mfrac><mi>x</mi><mn>2</mn></mfrac></mstyle><mo>+</mo><mn>1</mn></math>`;
  expect(me.fromMml(mml).equals(me.fromText("x/2+1"))).toBe(true);
  expect(me.fromMml(mml).equals(me.fromText("1"))).toBe(false);
});

test("fromMml reads the presentation inside <semantics>", () => {
  const mml =
    `<math ${MJ}><semantics><mrow><mn>2</mn><mi>x</mi></mrow>` +
    `<annotation encoding="application/x-tex">2x</annotation></semantics></math>`;
  expect(me.fromMml(mml).equals(me.fromText("2x"))).toBe(true);
});

test("fromMml of an nth root does not drop the radicand", () => {
  const mml = `<math ${MJ}><mroot><mi>x</mi><mn>3</mn></mroot></math>`;
  expect(me.fromMml(mml).equals(me.fromText("3^(1/3)"))).toBe(false);
});
