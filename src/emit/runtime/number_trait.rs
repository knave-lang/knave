use std::collections::BTreeSet;

use crate::emit::runtime_part::RuntimePart;

struct Conversion {
    part: RuntimePart,
    name: &'static str,
    input: &'static str,
}

pub struct NumberTrait<'p> {
    parts: &'p BTreeSet<RuntimePart>,
}

impl<'p> NumberTrait<'p> {
    const CONVERSIONS: &'static [Conversion] = &[
        Conversion {
            part: RuntimePart::FromLiteral,
            name: "from_literal",
            input: "i128",
        },
        Conversion {
            part: RuntimePart::FromFloatLiteral,
            name: "from_float_literal",
            input: "f64",
        },
    ];
    const DECLARATION: &'static str = "pub trait Number:\n    Copy + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self>\n    + AddAssign + SubAssign + MulAssign + DivAssign + RemAssign\n";
    const IMPLEMENTATIONS: &'static str = "macro_rules! numbers {\n    ($($number:ty),*) => {\n        $(\n            impl Number for $number ";
    const IMPLEMENTATIONS_END: &'static str = "\n        )*\n    };\n}\n\nnumbers!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);";
    const IMPLEMENTATION_INDENT: &'static str = "            ";

    pub fn new(parts: &'p BTreeSet<RuntimePart>) -> Self {
        Self { parts }
    }

    pub fn source(&self) -> String {
        [self.imports(), self.declaration(), self.implementations()].join("\n\n")
    }

    fn imports(&self) -> String {
        let negation = if self.parts.contains(&RuntimePart::Signed) {
            "Neg, "
        } else {
            ""
        };
        format!(
            "use std::ops::{{Add, AddAssign, Div, DivAssign, Mul, MulAssign, {negation}Rem, RemAssign, Sub, SubAssign}};"
        )
    }

    fn declaration(&self) -> String {
        let declarations: Vec<String> = self
            .conversions()
            .map(|conversion| {
                format!(
                    "    fn {}(value: {}) -> Self;",
                    conversion.name, conversion.input
                )
            })
            .collect();
        format!("{}{}", Self::DECLARATION, Self::body(&declarations, ""))
    }

    fn implementations(&self) -> String {
        let indent = Self::IMPLEMENTATION_INDENT;
        let definitions: Vec<String> = self
            .conversions()
            .map(|conversion| {
                format!(
                    "{indent}    fn {}(value: {}) -> Self {{\n{indent}        value as Self\n{indent}    }}",
                    conversion.name, conversion.input
                )
            })
            .collect();
        format!(
            "{}{}{}",
            Self::IMPLEMENTATIONS,
            Self::body(&definitions, indent),
            Self::IMPLEMENTATIONS_END
        )
    }

    fn conversions(&self) -> impl Iterator<Item = &'static Conversion> {
        Self::CONVERSIONS
            .iter()
            .filter(|conversion| self.parts.contains(&conversion.part))
    }

    fn body(members: &[String], indent: &str) -> String {
        if members.is_empty() {
            return "{}".to_string();
        }
        format!("{{\n{}\n{indent}}}", members.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::NumberTrait;
    use crate::emit::runtime_part::RuntimePart;

    struct WrittenTrait;

    impl WrittenTrait {
        fn beside(parts: &[RuntimePart]) -> String {
            let parts: BTreeSet<RuntimePart> = parts.iter().copied().collect();
            NumberTrait::new(&parts).source()
        }
    }

    #[test]
    fn the_negation_import_comes_only_with_the_signed_trait() {
        assert!(WrittenTrait::beside(&[RuntimePart::Signed]).contains("Neg, "));
        assert!(!WrittenTrait::beside(&[]).contains("Neg, "));
    }

    #[test]
    fn a_trait_without_a_conversion_has_an_empty_body() {
        let source = WrittenTrait::beside(&[]);
        assert!(source.contains("RemAssign\n{}\n\n"));
        assert!(source.contains("impl Number for $number {}\n"));
    }

    #[test]
    fn each_needed_conversion_is_declared_and_implemented() {
        let source =
            WrittenTrait::beside(&[RuntimePart::FromLiteral, RuntimePart::FromFloatLiteral]);
        for conversion in [
            "fn from_literal(value: i128) -> Self",
            "fn from_float_literal(value: f64) -> Self",
        ] {
            assert!(source.contains(&format!("{conversion};")), "{conversion}");
            assert!(source.contains(&format!("{conversion} {{")), "{conversion}");
        }
    }
}
