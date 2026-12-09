use super::PrimitiveType;
use super::lexeme::Lexeme;
use super::lexeme_brackets::LexemeBrackets;
use super::operand_bounds::OperandBounds;
use super::template_lexer::TemplateLexer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    Argument(usize),
    Constant(Option<i128>),
    Float,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Division {
    pub dividend: Operand,
    pub divisor: Operand,
    pub spans_the_template: bool,
}

pub(super) struct TemplateDivisions<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    bounds: OperandBounds<'l, 't>,
}

impl<'l, 't> TemplateDivisions<'l, 't> {
    const DIVISIONS: &'static str = "/%";
    const MULTIPLICATIVE: &'static str = "*/%";
    const NEGATION: char = '-';
    const GROUP: char = '(';
    const GROUP_END: char = ')';
    const CAST: &'static str = "as";
    const RADIX_PREFIXES: [(&'static str, u32); 3] = [("0x", 16), ("0o", 8), ("0b", 2)];

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            bounds: OperandBounds::new(lexemes),
        }
    }

    pub fn all(&self) -> Vec<Division> {
        self.lexemes
            .iter()
            .enumerate()
            .filter(|(_, lexeme)| Self::divides(lexeme))
            .map(|(position, _)| self.division_at(position))
            .collect()
    }

    fn divides(lexeme: &Lexeme) -> bool {
        matches!(lexeme, Lexeme::Symbol(symbol) if Self::DIVISIONS.contains(*symbol))
    }

    fn division_at(&self, position: usize) -> Division {
        let dividend_start = self.dividend_start(position);
        let divisor_end = self.bounds.end(position + 1);
        let depth = self.wrapping_depth();
        Division {
            dividend: dividend_start
                .map_or(Operand::Unknown, |start| self.operand(start, position - 1)),
            divisor: divisor_end.map_or(Operand::Unknown, |end| self.operand(position + 1, end)),
            spans_the_template: dividend_start == Some(depth)
                && divisor_end.map(|end| end + 1 + depth) == Some(self.lexemes.len()),
        }
    }

    fn dividend_start(&self, position: usize) -> Option<usize> {
        let start = self.bounds.start(position.checked_sub(1)?)?;
        (!self.continues_a_product(start)).then_some(start)
    }

    fn continues_a_product(&self, start: usize) -> bool {
        matches!(start.checked_sub(1).map(|before| self.lexemes[before]),
            Some(Lexeme::Symbol(symbol)) if Self::MULTIPLICATIVE.contains(symbol))
    }

    fn wrapping_depth(&self) -> usize {
        let brackets = LexemeBrackets::new(self.lexemes);
        let last = self.lexemes.len().saturating_sub(1);
        (0..self.lexemes.len() / 2)
            .take_while(|&depth| {
                self.lexemes[depth] == Lexeme::Symbol(Self::GROUP)
                    && brackets.matching_close(depth) == last - depth
            })
            .count()
    }

    fn operand(&self, start: usize, end: usize) -> Operand {
        let inside = self.lexemes.get(start..=end).unwrap_or_default();
        match Self::unwrapped(inside) {
            [Lexeme::Argument(index)] => Operand::Argument(*index),
            [Lexeme::Number(text)] => Operand::Constant(Self::integer_value(text)),
            [Lexeme::Symbol(Self::NEGATION), negated @ ..] => match Self::unwrapped(negated) {
                [Lexeme::Number(text)] => {
                    Operand::Constant(Self::integer_value(text).map(|value| -value))
                }
                _ => Operand::Unknown,
            },
            [.., Lexeme::Word(Self::CAST), Lexeme::Word(target)] if Self::names_float(target) => {
                Operand::Float
            }
            _ => Operand::Unknown,
        }
    }

    fn unwrapped<'s>(lexemes: &'s [Lexeme<'t>]) -> &'s [Lexeme<'t>] {
        match lexemes {
            [
                Lexeme::Symbol(Self::GROUP),
                inside @ ..,
                Lexeme::Symbol(Self::GROUP_END),
            ] if LexemeBrackets::new(lexemes).matching_close(0) == lexemes.len() - 1 => {
                Self::unwrapped(inside)
            }
            _ => lexemes,
        }
    }

    fn names_float(name: &str) -> bool {
        PrimitiveType::all()
            .filter(|primitive| primitive.is_float())
            .any(|primitive| primitive.names().rust() == name)
    }

    fn integer_value(text: &str) -> Option<i128> {
        let digits = PrimitiveType::all()
            .filter(|primitive| primitive.is_integer())
            .find_map(|primitive| text.strip_suffix(primitive.names().rust()))
            .unwrap_or(text);
        let digits = TemplateLexer::digits(digits);
        Self::RADIX_PREFIXES
            .iter()
            .find_map(|(prefix, radix)| {
                let rest = digits.strip_prefix(prefix)?;
                Some(i128::from_str_radix(rest, *radix).ok())
            })
            .unwrap_or_else(|| digits.parse().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::{Division, Operand};
    use crate::core::ParsedTemplate;

    struct DivisionsFixture;

    impl DivisionsFixture {
        fn divisions(text: &str) -> Vec<Division> {
            ParsedTemplate::parse(text)
                .expect("a valid template")
                .operation()
                .divisions()
        }
    }

    #[test]
    fn finds_a_division_between_placeholders() {
        assert_eq!(
            DivisionsFixture::divisions("{1} % {0}"),
            [Division {
                dividend: Operand::Argument(1),
                divisor: Operand::Argument(0),
                spans_the_template: true,
            }]
        );
        assert!(DivisionsFixture::divisions("{0} + {1}").is_empty());
    }

    #[test]
    fn reads_a_number_divisor() {
        for (text, value) in [
            ("{0} / 0", Some(0)),
            ("{0} % -1", Some(-1)),
            ("{0} / 1_000_i64", Some(1000)),
            ("{0} / 2.5", None),
            ("{0} / 0.", None),
            ("{0} / 0x0", Some(0)),
            ("{0} / 0b0", Some(0)),
            ("{0} / 0o17_i64", Some(15)),
            ("{0} / 0xFF", Some(255)),
            ("{0} / (2)", Some(2)),
            ("{0} / ((-1))", Some(-1)),
        ] {
            assert_eq!(
                DivisionsFixture::divisions(text),
                [Division {
                    dividend: Operand::Argument(0),
                    divisor: Operand::Constant(value),
                    spans_the_template: true,
                }],
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_number_dividend() {
        assert_eq!(
            DivisionsFixture::divisions("10 / {0}"),
            [Division {
                dividend: Operand::Constant(Some(10)),
                divisor: Operand::Argument(0),
                spans_the_template: true,
            }]
        );
    }

    #[test]
    fn reads_an_operand_in_parentheses() {
        assert_eq!(
            DivisionsFixture::divisions("({0}) / ({1})"),
            [Division {
                dividend: Operand::Argument(0),
                divisor: Operand::Argument(1),
                spans_the_template: true,
            }]
        );
    }

    #[test]
    fn reads_a_cast_to_a_float() {
        for text in [
            "{0} as f64 / ({1} as f64)",
            "{0} as f32 / {1} as f32",
            "({0} as f64) / ({1} as f64)",
        ] {
            assert_eq!(
                DivisionsFixture::divisions(text),
                [Division {
                    dividend: Operand::Float,
                    divisor: Operand::Float,
                    spans_the_template: true,
                }],
                "{text}"
            );
        }
    }

    #[test]
    fn reads_an_operand_after_an_operator_in_parentheses() {
        assert_eq!(
            DivisionsFixture::divisions("1 + ({0}) / 2"),
            [Division {
                dividend: Operand::Argument(0),
                divisor: Operand::Constant(Some(2)),
                spans_the_template: false,
            }]
        );
    }

    #[test]
    fn reads_a_dividend_that_continues_a_product_as_unknown() {
        for text in [
            "2 * {0} / -1",
            "{0} / {1} / -1",
            "2 * {0} / {1}",
            "(2 * 3) % {0} / -1",
            "{0} * -1 / -1",
            "{0} * -{1} / -1",
            "-{0} / -1",
            "-{0} as i64 / -1",
            "2 * {0} as i64 / -1",
            "{0}.0 / -1",
            "{0}.abs() / -1",
            "i64::MAX / -1",
            "{0}[0] / -1",
            "*{0} / -1",
            "!{0} / -1",
        ] {
            assert_eq!(
                DivisionsFixture::divisions(text)
                    .last()
                    .map(|division| division.dividend),
                Some(Operand::Unknown),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_negated_number_as_a_constant() {
        for (text, dividend, divisor) in [
            ("-3 / -1", Some(-3), Some(-1)),
            ("{0} - 3 / -(1)", Some(3), Some(-1)),
            ("(-3) / 2", Some(-3), Some(2)),
            ("((3)) / ((-1))", Some(3), Some(-1)),
        ] {
            let division = DivisionsFixture::divisions(text)[0];
            assert_eq!(
                (division.dividend, division.divisor),
                (Operand::Constant(dividend), Operand::Constant(divisor)),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_divisor_that_continues_as_unknown() {
        for text in [
            "{0} / -{1}",
            "{0} / 2.pow(1)",
            "{0} / {1}.0",
            "{0} / 2 as i64",
            "{0} / -(1 - 1)",
        ] {
            assert_eq!(
                DivisionsFixture::divisions(text)[0].divisor,
                Operand::Unknown,
                "{text}"
            );
        }
    }

    #[test]
    fn finds_whether_a_division_spans_the_template() {
        for (text, spans) in [
            ("({0} * 2.0) / ({1} * 3.0)", true),
            ("(({0} + 1) / (1 - 1)) as f64", false),
            ("1.0 + ((2 * 3) / (1 - 1)) as f64", false),
            ("{0} / (1 - 1) + 1", false),
            ("(({0} * 2.0) / ({1} * 3.0))", true),
            ("((({0} * 2.0) / ({1} * 3.0)))", true),
            ("(1.0 + ((2 * 3) / (1 - 1)) as f64)", false),
            ("-{0} / -{1}", true),
            ("({0} * 2.0) / -({1})", true),
        ] {
            assert_eq!(
                DivisionsFixture::divisions(text)[0].spans_the_template,
                spans,
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_computed_operand_as_unknown() {
        for text in [
            "{0} / (1 - 1)",
            "{0} / -{1}",
            "{0} / ({1}, 1).0",
            "{0} / {1}.0",
            "{0} / {1}[0]",
            "f({0}) / 2",
            "({0} + 1) / 2",
            "f::<i64>({0}) / 2",
            "{0} / {1} as i64",
            "{0} as i64 / 2",
        ] {
            let division = DivisionsFixture::divisions(text)[0];
            assert!(
                [division.dividend, division.divisor].contains(&Operand::Unknown),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_division_only_where_it_runs() {
        assert!(DivisionsFixture::divisions("stringify!({0} / 0)").is_empty());
        assert_eq!(
            DivisionsFixture::divisions("vec![{0} / 0]"),
            [Division {
                dividend: Operand::Argument(0),
                divisor: Operand::Constant(Some(0)),
                spans_the_template: false,
            }]
        );
    }
}
