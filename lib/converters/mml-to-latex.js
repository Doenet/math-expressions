// I would need var parseString = require('../node_modules/xml-parser/index.js'); for urequire?
import parseString from "xml-parser";

// fix missing semicolons
const entities = {
  "&#913;": "\\Alpha",
  "&Alpha;": "\\Alpha",
  "&#x0391;": "\\Alpha",
  "\\u0391;": "\\Alpha",
  "&#914;": "\\Beta",
  "&Beta;": "\\Beta",
  "&#x0392;": "\\Beta",
  "\\u0392;": "\\Beta",
  "&#915;": "\\Gamma",
  "&Gamma;": "\\Gamma",
  "&#x0393;": "\\Gamma",
  "\\u0393;": "\\Gamma",
  "&#916;": "\\Delta",
  "&Delta;": "\\Delta",
  "&#x0394;": "\\Delta",
  "\\u0394;": "\\Delta",
  "&#917;": "\\Epsilon",
  "&Epsilon;": "\\Epsilon",
  "&#x0395;": "\\Epsilon",
  "\\u0395;": "\\Epsilon",
  "&#918;": "\\Zeta",
  "&Zeta;": "\\Zeta",
  "&#x0396;": "\\Zeta",
  "\\u0396;": "\\Zeta",
  "&#919;": "\\Eta",
  "&Eta;": "\\Eta",
  "&#x0397;": "\\Eta",
  "\\u0397;": "\\Eta",
  "&#920;": "\\Theta",
  "&Theta;": "\\Theta",
  "&#x0398;": "\\Theta",
  "\\u0398;": "\\Theta",
  "&#921;": "\\Iota",
  "&Iota;": "\\Iota",
  "&#x0399;": "\\Iota",
  "\\u0399;": "\\Iota",
  "&#922;": "\\Kappa",
  "&Kappa;": "\\Kappa",
  "&#x039A;": "\\Kappa",
  "\\u039A;": "\\Kappa",
  "&#923;": "\\Lambda",
  "&Lambda;": "\\Lambda",
  "&#x039B;": "\\Lambda",
  "\\u039B;": "\\Lambda",
  "&#924;": "\\Mu",
  "&Mu;": "\\Mu",
  "&#x039C;": "\\Mu",
  "\\u039C;": "\\Mu",
  "&#925;": "\\Nu",
  "&Nu;": "\\Nu",
  "&#x039D;": "\\Nu",
  "\\u039D;": "\\Nu",
  "&#926;": "\\Xi",
  "&Xi;": "\\Xi",
  "&#x039E;": "\\Xi",
  "\\u039E;": "\\Xi",
  "&#927;": "\\Omicron",
  "&Omicron;": "\\Omicron",
  "&#x039F;": "\\Omicron",
  "\\u039F;": "\\Omicron",
  "&#928;": "\\Pi",
  "&Pi;": "\\Pi",
  "&#x03A0;": "\\Pi",
  "\\u03A0;": "\\Pi",
  "&#929;": "\\Rho",
  "&Rho;": "\\Rho",
  "&#x03A1;": "\\Rho",
  "\\u03A1;": "\\Rho",
  "&#931;": "\\Sigma",
  "&Sigma;": "\\Sigma",
  "&#x03A3;": "\\Sigma",
  "\\u03A3;": "\\Sigma",
  "&#932;": "\\Tau",
  "&Tau;": "\\Tau",
  "&#x03A4;": "\\Tau",
  "\\u03A4;": "\\Tau",
  "&#933;": "\\Upsilon",
  "&Upsilon;": "\\Upsilon",
  "&#x03A5;": "\\Upsilon",
  "\\u03A5;": "\\Upsilon",
  "&#934;": "\\Phi",
  "&Phi;": "\\Phi",
  "&#x03A6;": "\\Phi",
  "\\u03A6;": "\\Phi",
  "&#935;": "\\Chi",
  "&Chi;": "\\Chi",
  "&#x03A7;": "\\Chi",
  "\\u03A7;": "\\Chi",
  "&#936;": "\\Psi",
  "&Psi;": "\\Psi",
  "&#x03A8;": "\\Psi",
  "\\u03A8;": "\\Psi",
  "&#937;": "\\Omega",
  "&Omega;": "\\Omega",
  "&#x03A9;": "\\Omega",
  "\\u03A9;": "\\Omega",
  "&#945;": "\\alpha",
  "&alpha;": "\\alpha",
  "&#x03B1;": "\\alpha",
  "\\u03B1;": "\\alpha",
  "&#946;": "\\beta",
  "&beta;": "\\beta",
  "&#x03B2;": "\\beta",
  "\\u03B2;": "\\beta",
  "&#947;": "\\gamma",
  "&gamma;": "\\gamma",
  "&#x03B3;": "\\gamma",
  "\\u03B3;": "\\gamma",
  "&#948;": "\\delta",
  "&delta;": "\\delta",
  "&#x03B4;": "\\delta",
  "\\u03B4;": "\\delta",
  "&#949;": "\\epsilon",
  "&epsilon;": "\\epsilon",
  "&#x03B5;": "\\epsilon",
  "\\u03B5;": "\\epsilon",
  "&#950;": "\\zeta",
  "&zeta;": "\\zeta",
  "&#x03B6;": "\\zeta",
  "\\u03B6;": "\\zeta",
  "&#951;": "\\eta",
  "&eta;": "\\eta",
  "&#x03B7;": "\\eta",
  "\\u03B7;": "\\eta",
  "&#952;": "\\theta",
  "&theta;": "\\theta",
  "&#x03B8;": "\\theta",
  "\\u03B8;": "\\theta",
  "&#953;": "\\iota",
  "&iota;": "\\iota",
  "&#x03B9;": "\\iota",
  "\\u03B9;": "\\iota",
  "&#954;": "\\kappa",
  "&kappa;": "\\kappa",
  "&#x03BA;": "\\kappa",
  "\\u03BA;": "\\kappa",
  "&#955;": "\\lambda",
  "&lambda;": "\\lambda",
  "&#x03BB;": "\\lambda",
  "\\u03BB;": "\\lambda",
  "&#956;": "\\mu",
  "&mu;": "\\mu",
  "&#x03BC;": "\\mu",
  "\\u03BC;": "\\mu",
  "&#957;": "\\nu",
  "&nu;": "\\nu",
  "&#x03BD;": "\\nu",
  "\\u03BD;": "\\nu",
  "&#958;": "\\xi",
  "&xi;": "\\xi",
  "&#x03BE;": "\\xi",
  "\\u03BE;": "\\xi",
  "&#959;": "\\omicron",
  "&omicron;": "\\omicron",
  "&#x03BF;": "\\omicron",
  "\\u03BF;": "\\omicron",
  "&#960;": "\\pi",
  "&pi;": "\\pi",
  "&#x03C0;": "\\pi",
  "\\u03C0;": "\\pi",
  "&#961;": "\\rho",
  "&rho;": "\\rho",
  "&#x03C1;": "\\rho",
  "\\u03C1;": "\\rho",
  "&#962;": "\\sigma",
  ";": "\\sigma",
  "&#x03C2;": "\\sigma",
  "\\u03C2;": "\\sigma",
  "&#963;": "\\sigma",
  "&sigma;": "\\sigma",
  "&#x03C3;": "\\sigma",
  "\\u03C3;": "\\sigma",
  "&#964;": "\\tau",
  "&tau;": "\\tau",
  "&#x03C4;": "\\tau",
  "\\u03C4;": "\\tau",
  "&#965;": "\\upsilon",
  "&upsilon;": "\\upsilon",
  "&#x03C5;": "\\upsilon",
  "\\u03C5;": "\\upsilon",
  "&#966;": "\\phi",
  "&phi;": "\\phi",
  "&#x03C6;": "\\phi",
  "\\u03C6;": "\\phi",
  "&#967;": "\\chi",
  "&chi;": "\\chi",
  "&#x03C7;": "\\chi",
  "\\u03C7;": "\\chi",
  "&#968;": "\\psi",
  "&psi;": "\\psi",
  "&#x03C8;": "\\psi",
  "\\u03C8;": "\\psi",
  "&#969;": "\\omega",
  "&omega;": "\\omega",
  "&#x03C9;": "\\omega",
  "\\u03C9;": "\\omega",
  "&#x2212;": "-",
  "&minus;": "-",
  "&#x221E;": "\\infty",
  "&#8734;": "\\infty",
  "&infin;": "\\infty",
  "&sdot;": "\\cdot",
  "&#x22C5;": "\\cdot",
  "&#8901;": "\\cdot",
  "&times;": "\\times",
  "&#x00D7;": "\\times",
  "&#215;": "\\times",
  // MathJax renders a TeX * as U+2217 ASTERISK OPERATOR
  "&#x2217;": "\\cdot",
  "&#8727;": "\\cdot",
  "&lowast;": "\\cdot",
  "∗": "\\cdot",
  // Invisible operators. MathJax 4 writes implied multiplication (2x, n x^2)
  // as <mo>&#x2062;</mo>, which became an unparseable symbol.
  "&#x2062;": " ",
  "&#8290;": " ",
  "&InvisibleTimes;": " ",
  "&it;": " ",
  "⁢": " ",
  "&#x2061;": " ",
  "&#8289;": " ",
  "&ApplyFunction;": " ",
  "&af;": " ",
  "⁡": " ",
  "&#x2063;": ",",
  "&#8291;": ",",
  "&InvisibleComma;": ",",
  "&ic;": ",",
  "⁣": ",",
  "&#x2064;": "+",
  "&#8292;": "+",
  "⁤": "+",
};

// Prime marks. MathJax writes y' as <msup><mi>y</mi><mo>&#x2032;</mo></msup>
// (and y'' with a single U+2033), so a superscript made only of these is a
// derivative mark, not a power.
const primeMarks = {
  "&#x2032;": "'",
  "&#8242;": "'",
  "&prime;": "'",
  "′": "'",
  "&#x2033;": "''",
  "&#8243;": "''",
  "&Prime;": "''",
  "″": "''",
  "&#x2034;": "'''",
  "&#8244;": "'''",
  "&tprime;": "'''",
  "‴": "'''",
};

// Return the primes a superscript stands for (e.g. "''"), or undefined if the
// superscript is not made only of prime marks. y^{\prime} arrives as an mrow
// wrapping an mi, so look through mrows too.
function primesOf(node) {
  if (!node) {
    return undefined;
  }
  if (node.name === "mo" || node.name === "mi") {
    return primeMarks[(node.content || "").trim()];
  }
  if (node.name === "mrow" && node.children.length > 0) {
    const parts = node.children.map(primesOf);
    if (parts.every((p) => p !== undefined)) {
      return parts.join("");
    }
  }
  return undefined;
}

class mmlToLatex {
  // This is an awfully weak MathML parser, but it's good enough for what MathJax generates
  parse(mml) {
    // math identifier
    if (mml.name === "mi") {
      if (entities[mml.content]) {
        return entities[mml.content];
      }

      if (mml.content.length > 1) {
        return "\\" + mml.content;
      } else {
        return mml.content;
      }
    } else if (mml.name === "mn") {
      // math number
      return mml.content;
    } else if (mml.name === "msup") {
      // superscript, unless it is a derivative's prime marks
      const primes = primesOf(mml.children[1]);
      if (primes !== undefined) {
        return this.parse(mml.children[0]) + primes;
      }
      return (
        this.parse(mml.children[0]) + "^{" + this.parse(mml.children[1]) + "}"
      );
    } else if (mml.name === "mroot") {
      // root: <mroot> radicand index </mroot>
      return (
        "\\sqrt[" +
        this.parse(mml.children[1]) +
        "]{" +
        this.parse(mml.children[0]) +
        "}"
      );
    } else if (mml.name === "mfrac") {
      return (
        "\\frac{" +
        this.parse(mml.children[0]) +
        "}{" +
        this.parse(mml.children[1]) +
        "}"
      );
    } else if (mml.name === "msqrt") {
      // superscript
      return (
        "\\sqrt{" +
        mml.children
          .map(
            function (v, i) {
              return this.parse(v);
            }.bind(this),
          )
          .join(" ") +
        "}"
      );
    } else if (mml.name === "mo") {
      // math operator
      if (entities[mml.content]) {
        return entities[mml.content];
      } else if (mml.content === "&#x2061;") {
        return " ";
      } else {
        return mml.content;
      }
    } else if (
      mml.name === "mrow" &&
      mml.attributes.class === "MJX-TeXAtom-ORD"
    ) {
      return mml.children
        .map(
          function (v, i) {
            return this.parse(v);
          }.bind(this),
        )
        .join(" ");
    } else if (
      mml.name === "math" ||
      mml.name === "mrow" ||
      // Presentation wrappers: MathJax writes \dfrac{x}{2} as
      // <mstyle displaystyle="true"><mfrac>…</mfrac></mstyle>. Without a
      // case here the wrapper and its contents vanished, so \dfrac{x}{2}+1
      // read as +1.
      mml.name === "mstyle" ||
      mml.name === "mpadded" ||
      mml.name === "menclose"
    ) {
      return (
        "(" +
        mml.children
          .map(
            function (v, i) {
              return this.parse(v);
            }.bind(this),
          )
          .join(" ") +
        ")"
      );
    } else if (mml.name === "semantics" && mml.children.length > 0) {
      // The first child is the presentation; the rest are annotations.
      return this.parse(mml.children[0]);
    }
  }

  convert(xml) {
    var result = this.parse(parseString(xml).root);
    // console.log( "parsed =", JSON.stringify(result) );
    return result;
  }
}

export default mmlToLatex;
