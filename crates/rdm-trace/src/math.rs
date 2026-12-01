//! Shared formula AST (M20.11): ONE tree rendered as MathML in the UI,
//! OMML in the `.docx` and plain text in the PDF — golden tests pin the
//! three renderings so the same expression reads identically everywhere.

use serde::{Deserialize, Serialize};

/// Parent-operator precedence context for plain-text parenthesisation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Mul,
    Pow,
    Sub,
}

/// A minimal, deterministic math expression tree covering the Eurocode
/// formula vocabulary: symbols with subscripts, numbers, fractions,
/// products, sums, powers, square roots, comparisons and words
/// (`avec`, `≤`, `γ`…). Externally-tagged serde representation (the
/// tuple variants carry the payload directly).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Math {
    /// An identifier (`N_Ed` renders as symbol `N` + subscript `Ed`;
    /// plain symbols carry no underscore).
    Sym(String),
    /// A numeric literal (already canonically formatted by the caller).
    Num(String),
    /// A word / operator atom (`≤`, `avec`, `min`).
    Text(String),
    /// Sum of terms.
    Add(Vec<Math>),
    /// Product of factors.
    Mul(Vec<Math>),
    /// `a − b`.
    Sub(Box<Math>, Box<Math>),
    /// A fraction `a / b` (rendered stacked).
    Div(Box<Math>, Box<Math>),
    /// `a ^ b`.
    Pow(Box<Math>, Box<Math>),
    /// Subscript `a_b`.
    Subscript(Box<Math>, Box<Math>),
    /// Square root.
    Sqrt(Box<Math>),
    /// Parenthesised group.
    Paren(Box<Math>),
    /// A horizontal row (no operator spacing).
    Row(Vec<Math>),
}

/// Parenthesises a child when its precedence is lower than the parent
/// operator (add < mul < pow).
fn needs_parens(child: &Math, parent: Op) -> bool {
    matches!(
        (child, parent),
        (Math::Add(_) | Math::Sub(_, _), Op::Mul | Op::Pow | Op::Sub) | (Math::Mul(_), Op::Pow)
    )
}

impl Math {
    /// Symbol atom.
    #[must_use]
    pub fn sym(name: impl Into<String>) -> Math {
        Math::Sym(name.into())
    }

    /// Numeric atom (formatted by the caller).
    #[must_use]
    pub fn num(value: impl Into<String>) -> Math {
        Math::Num(value.into())
    }

    /// Word / operator atom.
    #[must_use]
    pub fn text(value: impl Into<String>) -> Math {
        Math::Text(value.into())
    }

    /// Fraction `a / b`.
    #[allow(clippy::should_implement_trait)]
    #[must_use]
    pub fn div(a: Math, b: Math) -> Math {
        Math::Div(Box::new(a), Box::new(b))
    }

    /// Product.
    #[allow(clippy::should_implement_trait)]
    #[must_use]
    pub fn mul(a: Math, b: Math) -> Math {
        Math::Mul(vec![a, b])
    }

    /// Sum.
    #[allow(clippy::should_implement_trait)]
    #[must_use]
    pub fn add(a: Math, b: Math) -> Math {
        Math::Add(vec![a, b])
    }

    /// Subscript `a_b` (splits `N_Ed`-style identifiers).
    #[allow(clippy::should_implement_trait)]
    #[must_use]
    pub fn sub(a: Math, b: Math) -> Math {
        Math::Subscript(Box::new(a), Box::new(b))
    }

    /// Power `a ^ b`.
    #[must_use]
    pub fn pow(a: Math, b: Math) -> Math {
        Math::Pow(Box::new(a), Box::new(b))
    }

    /// Square root.
    #[must_use]
    pub fn sqrt(a: Math) -> Math {
        Math::Sqrt(Box::new(a))
    }

    /// Parenthesised group.
    #[must_use]
    pub fn paren(a: Math) -> Math {
        Math::Paren(Box::new(a))
    }

    /// Renders the tree as a standalone MathML 3 `<math>` block
    /// (presentation markup, consumed by the "Why?" drawer).
    #[must_use]
    pub fn to_mathml(&self) -> String {
        format!("<math display=\"block\">{}</math>", self.mathml())
    }

    /// Renders the tree as an Office MathML (`m:oMath`) fragment for the
    /// `.docx` engine — Word and LibreOffice render it as a native equation.
    #[must_use]
    pub fn to_omml(&self) -> String {
        format!("<m:oMath>{}</m:oMath>", self.omml())
    }

    /// Renders the tree as plain text for the PDF engine (single line,
    /// `/` for fractions, `sqrt()` for roots, `^` for powers).
    #[must_use]
    pub fn to_plain(&self) -> String {
        self.plain()
    }

    fn mathml(&self) -> String {
        match self {
            Math::Sym(name) => identifier_mathml(name),
            Math::Num(value) => format!("<mn>{}</mn>", xml_escape(value)),
            Math::Text(word) => format!("<mo>{}</mo>", xml_escape(word)),
            Math::Add(terms) => join_mathml(terms, "<mo>+</mo>"),
            Math::Mul(factors) => join_mathml(factors, "<mo>⋅</mo>"),
            Math::Sub(a, b) => format!("{}<mo>−</mo>{}", a.mathml(), b.mathml()),
            Math::Div(a, b) => format!("<mfrac>{}{}</mfrac>", a.mathml(), b.mathml()),
            Math::Pow(a, b) => format!("<msup>{}{}</msup>", a.mathml(), b.mathml()),
            Math::Subscript(a, b) => format!("<msub>{}{}</msub>", a.mathml(), b.mathml()),
            Math::Sqrt(a) => format!("<msqrt>{}</msqrt>", a.mathml()),
            Math::Paren(a) => format!("<mrow><mo>(</mo>{}<mo>)</mo></mrow>", a.mathml()),
            Math::Row(items) => format!(
                "<mrow>{}</mrow>",
                items.iter().map(Math::mathml).collect::<String>()
            ),
        }
    }

    fn omml(&self) -> String {
        /// One OMML run (italic math text by default).
        fn run(text: &str) -> String {
            format!(
                "<m:r><m:t xml:space=\"preserve\">{}</m:t></m:r>",
                xml_escape(text)
            )
        }
        /// A plain (non-italic) operator run.
        fn plain_run(text: &str) -> String {
            format!(
                "<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>",
                xml_escape(text)
            )
        }
        match self {
            Math::Sym(name) => identifier_omml(name, &run),
            Math::Num(value) => run(value),
            Math::Text(word) => plain_run(word),
            Math::Add(terms) => join_omml(terms, "+"),
            Math::Mul(factors) => join_omml(factors, "⋅"),
            Math::Sub(a, b) => format!("{}{}{}", a.omml(), plain_run("−"), b.omml()),
            Math::Div(a, b) => format!(
                "<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>",
                a.omml(),
                b.omml()
            ),
            Math::Pow(a, b) => format!(
                "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
                a.omml(),
                b.omml()
            ),
            Math::Subscript(a, b) => format!(
                "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
                a.omml(),
                b.omml()
            ),
            Math::Sqrt(a) => format!(
                "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>",
                a.omml()
            ),
            Math::Paren(a) => format!("<m:d><m:e>{}</m:e></m:d>", a.omml()),
            Math::Row(items) => items.iter().map(Math::omml).collect(),
        }
    }

    fn plain(&self) -> String {
        let wrap = |child: &Math, parent: Op| -> String {
            if needs_parens(child, parent) {
                format!("({})", child.plain())
            } else {
                child.plain()
            }
        };
        match self {
            Math::Sym(name) => name.clone(),
            Math::Num(value) => value.clone(),
            Math::Text(word) => word.clone(),
            Math::Add(terms) => terms
                .iter()
                .map(|term| wrap(term, Op::Sub))
                .collect::<Vec<_>>()
                .join(" + "),
            Math::Mul(factors) => factors
                .iter()
                .map(|factor| wrap(factor, Op::Mul))
                .collect::<Vec<_>>()
                .join("·"),
            Math::Sub(a, b) => format!("{} − {}", wrap(a, Op::Sub), wrap(b, Op::Sub)),
            Math::Div(a, b) => format!("{} / {}", wrap(a, Op::Mul), wrap(b, Op::Mul)),
            Math::Pow(a, b) => format!("{}^{}", wrap(a, Op::Pow), wrap(b, Op::Sub)),
            Math::Subscript(a, b) => format!("{}_{}", a.plain(), b.plain()),
            Math::Sqrt(a) => format!("sqrt({})", a.plain()),
            Math::Paren(a) => format!("({})", a.plain()),
            Math::Row(items) => items.iter().map(Math::plain).collect(),
        }
    }
}

/// Splits `N_Ed`-style identifiers into base + subscript for MathML and
/// OMML (plain text keeps the underscore).
fn split_identifier(name: &str) -> (&str, Option<&str>) {
    match name.split_once('_') {
        Some((base, subscript)) if !base.is_empty() && !subscript.is_empty() => {
            (base, Some(subscript))
        }
        _ => (name, None),
    }
}

fn identifier_mathml(name: &str) -> String {
    match split_identifier(name) {
        (base, Some(sub)) => format!(
            "<msub><mi>{}</mi><mi>{}</mi></msub>",
            xml_escape(base),
            xml_escape(sub)
        ),
        (base, None) => format!("<mi>{}</mi>", xml_escape(base)),
    }
}

fn identifier_omml(name: &str, run: &dyn Fn(&str) -> String) -> String {
    match split_identifier(name) {
        (base, Some(sub)) => format!(
            "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
            run(base),
            run(sub)
        ),
        (base, None) => run(base),
    }
}

fn join_mathml(items: &[Math], operator: &str) -> String {
    items
        .iter()
        .map(Math::mathml)
        .collect::<Vec<_>>()
        .join(operator)
}

fn join_omml(items: &[Math], operator_text: &str) -> String {
    let operator = format!(
        "<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>",
        xml_escape(operator_text)
    );
    items
        .iter()
        .map(Math::omml)
        .collect::<Vec<_>>()
        .join(&operator)
}

/// Minimal XML text escaping (MathML/OMML fragments live inside XML docs).
#[must_use]
pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M20.11 golden: the §6.2.5 bending resistance formula renders
    /// identically (across runs) as MathML, OMML and text.
    #[test]
    fn bending_resistance_renders_identically_across_three_outputs() {
        let formula = Math::div(
            Math::mul(Math::sym("W_pl,y"), Math::sym("f_y")),
            Math::sym("γ_M0"),
        );
        let mathml = formula.to_mathml();
        let omml = formula.to_omml();
        let plain = formula.to_plain();

        // Same AST → same rendering on every call (golden stability).
        assert_eq!(mathml, formula.to_mathml());
        assert_eq!(omml, formula.to_omml());
        assert_eq!(plain, formula.to_plain());

        // MathML: fraction with the three identifiers.
        assert!(mathml.starts_with("<math display=\"block\"><mfrac>"));
        assert!(mathml.contains("<msub><mi>W</mi><mi>pl,y</mi></msub>"));
        assert!(mathml.contains("<mi>f</mi>"));
        assert!(mathml.contains("<mi>γ</mi>"));
        // OMML: Office fraction.
        assert!(omml.starts_with("<m:oMath><m:f><m:num>"));
        assert!(omml.contains("<m:sSub><m:e><m:r><m:t xml:space=\"preserve\">W</m:t></m:r>"));
        // Text: single line with `/`.
        assert_eq!(plain, "W_pl,y·f_y / γ_M0");
    }

    /// Nested construction (sqrt + power + fraction) survives all three
    /// renderers with matching structure.
    #[test]
    fn nested_formula_round_trips_through_all_renderers() {
        // N_cr = π²·E·I / L_cr²
        let ncr = Math::div(
            Math::mul(
                Math::pow(Math::num("π"), Math::num("2")),
                Math::mul(Math::sym("E"), Math::sym("I")),
            ),
            Math::pow(Math::sym("L_cr"), Math::num("2")),
        );
        let plain = ncr.to_plain();
        assert_eq!(plain, "π^2·E·I / L_cr^2");
        assert!(
            ncr.to_mathml()
                .contains("<msup><msub><mi>L</mi><mi>cr</mi></msub><mn>2</mn></msup>")
        );
        assert!(ncr.to_omml().contains("<m:sSup>"));
        // λ̄ = sqrt(A·fy / N_cr) renders as sqrt(...) in text.
        let lambda = Math::sqrt(Math::div(Math::sym("A"), Math::sym("N_cr")));
        assert_eq!(lambda.to_plain(), "sqrt(A / N_cr)");
        assert!(
            lambda
                .to_mathml()
                .starts_with("<math display=\"block\"><msqrt>")
        );
        assert!(lambda.to_omml().contains("<m:rad>"));
    }

    /// XML escaping keeps injected markup inert.
    #[test]
    fn text_atoms_are_xml_escaped() {
        let m = Math::text("a<b & c>d");
        assert!(!m.to_mathml().contains("a<b"));
        assert!(m.to_mathml().contains("&lt;"));
        assert!(!m.to_omml().contains("c>d"));
    }

    /// Math AST serializes (it rides in the graph JSON).
    #[test]
    fn ast_serde_round_trip() {
        let m = Math::div(Math::sym("V_Ed"), Math::sym("V_Pl,Rd"));
        let json = serde_json::to_string(&m).expect("ast serializes");
        let back: Math = serde_json::from_str(&json).expect("ast deserializes");
        assert_eq!(m, back);
    }

    /// Precedence parenthesisation: (a + b)·c keeps its parentheses,
    /// a·b^c needs none.
    #[test]
    fn plain_parenthesisation_follows_precedence() {
        let m = Math::mul(Math::add(Math::sym("a"), Math::sym("b")), Math::sym("c"));
        assert_eq!(m.to_plain(), "(a + b)·c");
        let m2 = Math::pow(Math::sym("L_cr"), Math::num("2"));
        assert_eq!(m2.to_plain(), "L_cr^2");
        let m3 = Math::mul(
            Math::Sub(Box::new(Math::sym("a")), Box::new(Math::sym("b"))),
            Math::sym("c"),
        );
        assert_eq!(m3.to_plain(), "(a − b)·c");
    }
}
